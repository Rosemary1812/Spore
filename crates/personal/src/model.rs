use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Serialize, Deserialize)]
pub struct Input {
    pub id: String,
    pub text: String,
    pub assignment: Option<String>,
    pub status: String,
    #[serde(default)]
    pub revision: u32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    pub settings: Settings,
    pub session: String,
    pub status: String,
    pub activity: String,
    pub error: String,
    pub messages: Vec<Message>,
    pub memories: Vec<Memory>,
    #[serde(default)]
    pub memory_records: Vec<Value>,
    pub queue: Vec<Input>,
    pub approvals: Vec<Approval>,
}

impl Member {
    pub fn new(settings: Settings) -> Self {
        Self {
            id: id(),
            settings,
            session: id(),
            status: "idle".into(),
            activity: String::new(),
            error: String::new(),
            messages: vec![],
            memories: vec![],
            memory_records: vec![],
            queue: vec![],
            approvals: vec![],
        }
    }
    pub fn writes_project(&self) -> bool {
        matches!(self.settings.kernel.as_str(), "codex" | "claude")
    }
    fn link(&mut self, text: String, agent: &str, task: &str) {
        self.messages.push(Message {
            id: id(),
            role: "agent".into(),
            text,
            status: "sent".into(),
            at: now(),
            related_agent_id: agent.into(),
            related_task_id: task.into(),
            ..Default::default()
        });
    }
    pub fn summary(&self) -> Agent {
        Agent {
            id: self.id.clone(),
            name: self.settings.name.clone(),
            kernel: self.settings.kernel.clone(),
            duty: self.settings.duty.clone(),
            status: self.status.clone(),
            activity: self.activity.clone(),
        }
    }
    pub fn enqueue(
        &mut self,
        mid: String,
        body: String,
        visible: String,
        role: &str,
        reply_to: String,
        assignment: Option<String>,
    ) {
        self.messages.push(Message {
            id: mid.clone(),
            role: role.into(),
            text: visible,
            reply_to,
            status: "queued".into(),
            at: now(),
            related_task_id: assignment.clone().unwrap_or_default(),
            ..Default::default()
        });
        self.queue.push(Input {
            id: mid,
            text: body,
            status: "queued".into(),
            assignment,
            revision: 0,
        });
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub sequence: u32,
    pub main: String,
    pub members: BTreeMap<String, Member>,
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub uncertain_dirs: BTreeMap<PathBuf, String>,
}
impl Workspace {
    pub fn new(root: &std::path::Path) -> Self {
        let main = Member::new(Settings {
            name: "小满".into(),
            duty: "协助用户安排和跟进工作".into(),
            kernel: "wuu".into(),
            workspace: root.join("workspace").to_string_lossy().into_owned(),
            pi_path: std::env::var("PERSONAL_PI").unwrap_or_else(|_| "pi".into()),
            codex_path: std::env::var("PERSONAL_CODEX").unwrap_or_else(|_| "codex".into()),
            ..Default::default()
        });
        Self {
            sequence: 0,
            main: main.id.clone(),
            members: BTreeMap::from([(main.id.clone(), main)]),
            tasks: vec![],
            uncertain_dirs: Default::default(),
        }
    }
    pub fn writer_blocked(&self, aid: &str) -> Option<String> {
        let a = &self.members[aid];
        if !a.writes_project() {
            return None;
        }
        let dir = fs::canonicalize(&a.settings.workspace).ok()?;
        if let Some(held) = self.uncertain_dirs.get(&dir) {
            return Some(format!("项目有待核查执行（{}），确认后才能继续", held));
        }
        self.members
            .values()
            .find(|other| {
                other.id != aid
                    && other.writes_project()
                    && other.queue.iter().any(|q| q.status == "sending")
                    && fs::canonicalize(&other.settings.workspace).ok().as_ref() == Some(&dir)
            })
            .map(|other| format!("等待 {} 释放项目目录", other.settings.name))
    }
    pub fn member(&self, id: &str) -> Result<&Member, String> {
        self.members.get(id).ok_or_else(|| "Agent 不存在".into())
    }
    pub fn member_mut(&mut self, id: &str) -> Result<&mut Member, String> {
        self.members
            .get_mut(id)
            .ok_or_else(|| "Agent 不存在".into())
    }
    pub fn view(&self, aid: &str) -> Result<Snapshot, String> {
        let a = self.member(aid)?;
        Ok(Snapshot {
            sequence: self.sequence,
            main_agent_id: self.main.clone(),
            selected_agent_id: aid.into(),
            agents: self.members.values().map(Member::summary).collect(),
            settings: a.settings.clone(),
            main_status: a.status.clone(),
            activity: a.activity.clone(),
            error: a.error.clone(),
            pi_session: a.session.clone(),
            messages: a.messages.clone(),
            tasks: self
                .tasks
                .iter()
                .filter(|t| t.assignee_id == aid || t.requester_id == aid)
                .cloned()
                .collect(),
            approvals: a.approvals.clone(),
            memories: a.memories.clone(),
        })
    }
    pub fn create(&mut self, caller: &str, args: &Value) -> Result<Value, String> {
        let name = required(args, "name")?;
        let duty = required(args, "duty")?;
        if self.members.values().any(|a| a.settings.name == name) {
            return Err("已有同名 Agent，请选择该身份或使用新名字".into());
        }
        let mut settings = self.member(caller)?.settings.clone();
        settings.name = name;
        settings.duty = duty;
        if let Some(k) = args["kernel"].as_str() {
            settings.kernel = kernel(k)?.into()
        }
        let member = Member::new(settings);
        let summary = member.summary();
        self.member_mut(caller)?.link(
            format!("已创建 {} · {}", summary.name, summary.duty),
            &summary.id,
            "",
        );
        self.members.insert(member.id.clone(), member);
        Ok(json!(summary))
    }
    pub fn chat(
        &mut self,
        aid: &str,
        mid: String,
        text: String,
        reply: String,
        task_id: String,
    ) -> Result<(), String> {
        let member = self.member(aid)?;
        if member.messages.iter().any(|m| m.id == mid) {
            return Ok(());
        }
        let quoted = if reply.is_empty() {
            None
        } else {
            Some(
                member
                    .messages
                    .iter()
                    .find(|m| m.id == reply)
                    .ok_or("引用消息不存在")?,
            )
        };
        let body = if let Some(m) = quoted {
            format!("引用消息 [{}]：\n{}\n\n{}", m.id, m.text, text)
        } else {
            text.clone()
        };
        let explicit = if !task_id.is_empty() {
            Some(task_id)
        } else {
            quoted
                .map(|m| m.related_task_id.clone())
                .filter(|id| !id.is_empty())
        };
        let target = if let Some(tid) = explicit {
            self.tasks.iter().position(|t| {
                t.id == tid
                    && t.assignee_id == aid
                    && !matches!(
                        t.status.as_str(),
                        "unknown" | "completed" | "cancelled" | "failed"
                    )
            })
        } else if reply.is_empty() {
            let mut iter = self.tasks.iter().enumerate().filter(|(_, t)| {
                t.assignee_id == aid
                    && matches!(
                        t.status.as_str(),
                        "queued" | "running" | "waiting" | "review"
                    )
            });
            let first = iter.next().map(|(idx, _)| idx);
            if iter.next().is_none() { first } else { None }
        } else {
            None
        };
        if let Some(idx) = target {
            let task = &mut self.tasks[idx];
            task.goal = format!("{}\n用户补充：{}", task.goal, text);
            task.revision += 1;
            task.status = "queued".into();
            task.review.clear();
            task.result.clear();
            task.error.clear();
            let tid = task.id.clone();
            let revision = task.revision;
            let requester = task.requester_id.clone();
            let instructions = format!(
                "用户对事项 {} 更新了要求（第 {} 版）：\n{}\n当前输入：{}",
                tid, revision, task.goal, body
            );
            let member = self.member_mut(aid)?;
            let mut superseded = Vec::new();
            member.queue.retain(|q| {
                let skip = q.assignment.as_ref() == Some(&tid) && q.status == "queued";
                if skip {
                    superseded.push(q.id.clone())
                };
                !skip
            });
            for msg in &mut member.messages {
                if superseded.contains(&msg.id) {
                    msg.status = "superseded".into()
                }
            }
            member.enqueue(
                mid,
                instructions,
                text.clone(),
                "user",
                reply,
                Some(tid.clone()),
            );
            member.queue.last_mut().unwrap().revision = revision;
            let name = member.settings.name.clone();
            self.member_mut(&requester)?
                .link(format!("用户向 {name} 补充要求：{text}"), aid, &tid);
        } else {
            self.member_mut(aid)?
                .enqueue(mid, body, text, "user", reply, None);
        }
        Ok(())
    }
    pub fn assign(
        &mut self,
        from: &str,
        args: &Value,
        resume: bool,
        user: bool,
    ) -> Result<Value, String> {
        let goal = required(args, "goal")?;
        let (mut task, to) = if resume {
            let t = self
                .tasks
                .iter()
                .find(|t| {
                    t.id == text(args, "id")
                        && (t.requester_id == from || (user && t.assignee_id == from))
                })
                .ok_or("找不到自己派发的事项")?;
            if !matches!(
                t.status.as_str(),
                "completed" | "review" | "failed" | "cancelled"
            ) {
                return Err("该事项尚未结束或需核查".into());
            }
            (t.clone(), t.assignee_id.clone())
        } else {
            let to = required(args, "target_id")?;
            self.member(&to)?;
            let parent = self
                .member(from)?
                .queue
                .iter()
                .find(|q| q.status == "sending")
                .and_then(|q| q.assignment.clone())
                .unwrap_or_default();
            (
                Task {
                    id: id(),
                    title: required(args, "title")?,
                    requester_id: from.into(),
                    assignee_id: to.clone(),
                    parent_id: parent,
                    cwd: self.member(&to)?.settings.workspace.clone(),
                    ..Default::default()
                },
                to,
            )
        };
        let mut predecessor = Some(&task);
        while let Some(p) = predecessor {
            if p.requester_id == to {
                return Err("不能向当前事项链上的 Agent 循环派发".into());
            }
            predecessor = self.tasks.iter().find(|t| t.id == p.parent_id);
        }
        task.goal = goal.clone();
        task.status = "queued".into();
        task.revision += 1;
        task.result.clear();
        task.review.clear();
        task.error.clear();
        task.turn.clear();
        let mid = id();
        let source = self.member(from)?.settings.name.clone();
        let visible = format!("{} 委派：{}\n{}", source, task.title, goal);
        let body = format!(
            "{}\n事项编号 {}，要求版本 {}。请处理或委派后续工作，将本回合的结果交回委托方。",
            visible, task.id, task.revision
        );
        let a = self.member_mut(&to)?;
        a.enqueue(
            mid,
            body,
            visible,
            "agent",
            String::new(),
            Some(task.id.clone()),
        );
        a.queue.last_mut().unwrap().revision = task.revision;
        a.messages.last_mut().unwrap().related_agent_id = from.into();
        let to_name = a.settings.name.clone();
        self.member_mut(from)?
            .link(format!("已交给 {to_name}：{}", task.title), &to, &task.id);
        if let Some(t) = self.tasks.iter_mut().find(|t| t.id == task.id) {
            *t = task.clone()
        } else {
            self.tasks.push(task.clone())
        }
        Ok(json!({"id":task.id,"agent_id":to,"status":"queued"}))
    }
    pub fn finish(&mut self, aid: &str, q: &Input, reply: &str, status: &str, reason: &str) {
        let a = self.members.get_mut(aid).unwrap();
        if status == "unknown" && a.writes_project() {
            if let Ok(dir) = fs::canonicalize(&a.settings.workspace) {
                self.uncertain_dirs.insert(dir, q.id.clone());
            }
        }
        a.queue.retain(|i| i.id != q.id);
        if !a.queue.iter().any(|q| q.status == "sending") {
            a.status = if matches!(status, "failed" | "unknown") {
                "error"
            } else {
                "idle"
            }
            .into();
            a.activity.clear();
            a.error = reason.into();
        }
        if let Some(m) = a.messages.iter_mut().find(|m| m.id == q.id) {
            m.status = match status {
                "review" => "sent",
                "unknown" => "interrupted",
                other => other,
            }
            .into();
        }
        let output_id = format!("reply:{}", q.id);
        let streamed = a.messages.iter_mut().find(|m| m.id == output_id);
        let reply_status = if status == "review" {
            "sent"
        } else {
            "interrupted"
        };
        if let Some(existing) = streamed {
            if !reply.is_empty() {
                existing.text = reply.into()
            }
            existing.status = reply_status.into();
        } else if !reply.is_empty() {
            a.messages.push(Message {
                id: output_id,
                role: "assistant".into(),
                text: reply.into(),
                status: reply_status.into(),
                at: now(),
                reply_to: a
                    .messages
                    .iter()
                    .find(|m| m.id == q.id)
                    .map(|m| m.reply_to.clone())
                    .unwrap_or_default(),
                related_task_id: q.assignment.clone().unwrap_or_default(),
                ..Default::default()
            });
        }
        for p in &mut a.approvals {
            if p.status == "pending" && !a.queue.iter().any(|q| q.status == "sending") {
                p.status = "expired".into()
            }
        }
        let Some(tid) = &q.assignment else { return };
        let waiting = status == "review"
            && self.tasks.iter().any(|t| {
                t.parent_id == *tid
                    && !matches!(t.status.as_str(), "completed" | "failed" | "cancelled")
            });
        let Some(t) = self.tasks.iter_mut().find(|t| &t.id == tid) else {
            return;
        };
        if q.revision != 0 && t.revision != q.revision {
            t.trace.push_str(&format!(
                "\n第 {} 版执行记录（已被新要求替代）：{} {}\n",
                q.revision, status, reply
            ));
            return;
        }
        if t.status == "completed" {
            return;
        }
        if waiting {
            t.status = "waiting".into();
            return;
        }
        t.status = status.into();
        t.result = reply.into();
        t.error = reason.into();
        let requester = t.requester_id.clone();
        let parent = t.parent_id.clone();
        let report = format!(
            "{} 的事项报告：{}（task_id={}，requirements_revision={}，worker_request_id={}，{}）\n{}\n{}",
            a.settings.name, t.title, t.id, t.revision, t.turn, status, reply, reason
        );
        let read = format!(
            "以下是执行结果材料：\n{report}\n请对照要求检查，再用 task_review 或 task_continue 跟进。"
        );
        let parent_task = self
            .tasks
            .iter()
            .find(|p| p.id == parent && matches!(p.status.as_str(), "running" | "waiting"));
        let parent_assignment = parent_task.map(|p| p.id.clone());
        let revision = parent_task.map(|p| p.revision).unwrap_or(0);
        let recipient = self.members.get_mut(&requester).unwrap();
        recipient.enqueue(
            id(),
            read,
            report,
            "agent",
            String::new(),
            parent_assignment,
        );
        recipient.queue.last_mut().unwrap().revision = revision;
        let msg = recipient.messages.last_mut().unwrap();
        msg.related_agent_id = aid.into();
        msg.related_task_id = tid.clone();
    }
    pub fn recover(&mut self) {
        let ids: Vec<_> = self.members.keys().cloned().collect();
        for aid in ids {
            let inflight: Vec<_> = self.members[&aid]
                .queue
                .iter()
                .filter(|q| q.status == "sending")
                .cloned()
                .collect();
            for q in inflight {
                self.finish(
                    &aid,
                    &q,
                    "",
                    "unknown",
                    "后台重启，执行结果待核查，不会自动重发",
                )
            }
            let a = self.members.get_mut(&aid).unwrap();
            if a.status != "error" {
                a.status = "idle".into();
                a.activity.clear()
            }
        }
    }
}
pub fn kernel(value: &str) -> Result<&str, String> {
    match value {
        "wuu" | "pi" | "codex" | "claude" => Ok(value),
        _ => Err("不支持的内核".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn create(w: &mut Workspace, owner: &str, name: &str, kernel: &str) -> String {
        text(
            &w.create(
                owner,
                &json!({"name":name,"duty":"负责测试","kernel":kernel}),
            )
            .unwrap(),
            "id",
        )
    }
    fn assign(w: &mut Workspace, from: &str, to: &str) -> String {
        text(
            &w.assign(
                from,
                &json!({"title":"核验","goal":"检查原始记录","target_id":to}),
                false,
                false,
            )
            .unwrap(),
            "id",
        )
    }
    fn begin(w: &mut Workspace, aid: &str) -> Input {
        let q = w
            .members
            .get_mut(aid)
            .unwrap()
            .queue
            .iter_mut()
            .find(|q| q.status == "queued")
            .unwrap();
        q.status = "sending".into();
        let q = q.clone();
        if let Some(ref id) = q.assignment {
            let t = w.tasks.iter_mut().find(|t| t.id == *id).unwrap();
            t.turn = q.id.clone();
            t.status = "running".into()
        }
        q
    }
    #[test]
    fn nested_reports_follow_direct_delegation_and_wait_for_children() {
        let mut w = Workspace::new(std::path::Path::new("/tmp"));
        let main = w.main.clone();
        let design = create(&mut w, &main, "设计", "pi");
        let dev = create(&mut w, &design, "开发", "codex");
        let parent = assign(&mut w, &main, &design);
        let first = begin(&mut w, &design);
        let child = assign(&mut w, &design, &dev);
        assert!(
            w.assign(
                &design,
                &json!({"title":"循环","goal":"返回","target_id":main}),
                false,
                false
            )
            .is_err()
        );
        w.finish(&design, &first, "已交给开发", "review", "");
        assert_eq!(
            w.tasks.iter().find(|t| t.id == parent).unwrap().status,
            "waiting"
        );
        assert!(w.members[&main].queue.is_empty());
        let work = begin(&mut w, &dev);
        w.finish(&dev, &work, "测试通过", "review", "");
        let check = begin(&mut w, &design);
        assert_eq!(check.assignment.as_deref(), Some(parent.as_str()));
        assert!(check.text.contains(&work.id));
        w.tasks.iter_mut().find(|t| t.id == child).unwrap().status = "completed".into();
        w.finish(&design, &check, "已核对结果", "review", "");
        assert_eq!(w.members[&main].queue.len(), 1);
        let report = w.members[&main].messages.last().unwrap();
        assert_eq!(report.related_agent_id, design);
        assert_eq!(report.related_task_id, parent);
    }
    #[test]
    fn user_supplement_invalidates_old_run_and_stale_review() {
        let mut w = Workspace::new(std::path::Path::new("/tmp"));
        let main = w.main.clone();
        let dev = create(&mut w, &main, "执行", "pi");
        let task = assign(&mut w, &main, &dev);
        let first = begin(&mut w, &dev);
        w.chat(
            &dev,
            "new".into(),
            "加上一项校验".into(),
            String::new(),
            String::new(),
        )
        .unwrap();
        w.finish(&dev, &first, "第一版", "review", "");
        assert!(w.members[&main].queue.is_empty());
        let second = begin(&mut w, &dev);
        assert_eq!(second.revision, 2);
        w.finish(&dev, &second, "第二版", "review", "");
        let t = w.tasks.iter().find(|t| t.id == task).unwrap();
        assert_eq!(t.result, "第二版");
        assert!(t.trace.contains("第一版"));
        let stale = json!({"id":t.id,"requirements_revision":1,"worker_request_id":first.id,"summary":"验收","accept":true,"evidence":["第二版报告"]});
        assert!(super::super::review(&stale, t).is_err());
        let mut ok = stale;
        ok["requirements_revision"] = json!(t.revision);
        ok["worker_request_id"] = json!(t.turn);
        assert_eq!(super::super::review(&ok, t).unwrap()["decision"], "accept");
    }
    #[test]
    fn crash_reserves_project_until_review_and_does_not_requeue_input() {
        let mut w = Workspace::new(std::path::Path::new("/tmp"));
        let main = w.main.clone();
        let dev = create(&mut w, &main, "开发", "codex");
        for a in w.members.values_mut() {
            a.settings.workspace = "/tmp".into()
        }
        w.chat(
            &dev,
            "write".into(),
            "修改".into(),
            String::new(),
            String::new(),
        )
        .unwrap();
        begin(&mut w, &dev);
        w.recover();
        assert!(w.members[&dev].queue.is_empty());
        assert!(w.writer_blocked(&dev).unwrap().contains("write"));
        assert!(w.writer_blocked(&main).is_none());
        let a = &w.members[&dev];
        assert_eq!(a.messages.last().unwrap().status, "interrupted");
    }
}
