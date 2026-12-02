use super::*;
use std::{
    io::{BufRead, BufReader},
    process::{Child, ChildStdin, Command, Stdio},
    time::Instant,
};

pub enum Control {
    Stop(String),
    Approval(String, String),
}
struct Process {
    child: Child,
    stdin: ChildStdin,
    events: mpsc::Receiver<Value>,
}
impl Drop for Process {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            unsafe { libc::kill(self.child.id() as i32, libc::SIGTERM) };
            for _ in 0..20 {
                if self.child.try_wait().ok().flatten().is_some() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}
impl Process {
    fn send(&mut self, msg: Value) -> Result<(), String> {
        writeln!(self.stdin, "{msg}")
            .and_then(|_| self.stdin.flush())
            .map_err(|e| e.to_string())
    }
}
fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn start(app: &App, member: &Member, token: &str) -> Result<Process, String> {
    let settings = &member.settings;
    let dir = app.root.join("agents").join(&member.id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let command = match settings.kernel.as_str() {
        "pi" => PathBuf::from(&settings.pi_path),
        "wuu" => std::env::var_os("PERSONAL_WUU")
            .map(PathBuf::from)
            .unwrap_or_else(|| repo().join("wuu/bin/personal-wuu")),
        "codex" | "claude" => std::env::var_os("PERSONAL_EXTERNAL")
            .map(PathBuf::from)
            .unwrap_or_else(|| repo().join("engines/agent.py")),
        _ => return Err("不支持的内核".into()),
    };
    let mut cmd = Command::new(&command);
    if settings.kernel == "pi" {
        let ext = std::env::var_os("PERSONAL_EXTENSION")
            .map(PathBuf::from)
            .unwrap_or_else(|| repo().join("extensions/coordinator.mjs"));
        cmd.args([
            "--mode",
            "rpc",
            "--no-extensions",
            "--no-skills",
            "--no-mcp",
            "--no-context-files",
            "--no-builtin-tools",
            "--no-prompt-templates",
            "--no-themes",
            "--offline",
            "--thinking",
            "low",
            "--session-id",
            &member.session,
            "--session-dir",
        ])
        .arg(&dir)
        .arg("--extension")
        .arg(ext);
        if !settings.provider.is_empty() && !settings.model.is_empty() {
            cmd.args(["--provider", &settings.provider, "--model", &settings.model]);
        }
        if settings.provider == "openai-codex" && app.root.join("pi-profile/models.json").is_file()
        {
            cmd.env("PI_CODING_AGENT_DIR", app.root.join("pi-profile"));
        }
    }
    cmd.env("PERSONAL_KERNEL", &settings.kernel)
        .env("PERSONAL_ENDPOINT", format!("http://{}/rpc", app.address))
        .env("PERSONAL_ENGINE_TOKEN", token)
        .env("PERSONAL_AGENT_ID", &member.id)
        .env("PERSONAL_AGENT_SESSION", &member.session)
        .env("PERSONAL_AGENT_DIR", &dir)
        .env("PERSONAL_AGENT_NAME", &settings.name)
        .env("PERSONAL_AGENT_DUTY", &settings.duty)
        .env("PERSONAL_CODEX", &settings.codex_path)
        .current_dir(&settings.workspace)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(
            OpenOptions::new()
                .append(true)
                .create(true)
                .open(dir.join("engine.log"))
                .map_err(|e| e.to_string())?,
        );
    let mut child = cmd.spawn().map_err(|e| {
        format!(
            "启动 {} 内核失败（{}）：{}",
            settings.kernel,
            command.display(),
            e
        )
    })?;
    let stdout = child.stdout.take().unwrap();
    let stdin = child.stdin.take().unwrap();
    let (tx, events) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str(&line) {
                if tx.send(v).is_err() {
                    break;
                }
            }
        }
    });
    Ok(Process {
        child,
        stdin,
        events,
    })
}
pub fn actor(app: App, aid: &str, rx: mpsc::Receiver<Control>) {
    loop {
        let ready = {
            let db = app.db.lock().unwrap();
            let m = &db.state.members[aid];
            m.queue.iter().any(|q| q.status == "queued")
                && !db
                    .state
                    .writer_blocked(aid)
                    .is_some_and(|reason| reason == m.activity)
        };
        if !ready {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        let next = app
            .edit(|w| {
                if let Some(reason) = w.writer_blocked(aid) {
                    let m = w.member_mut(aid)?;
                    m.activity = reason;
                    m.status = "waiting".into();
                    return Ok(None);
                }
                let member = w.member_mut(aid)?;
                let handoff = member
                    .queue
                    .iter()
                    .position(|q| q.status == "handoff")
                    .map(|idx| member.queue.remove(idx).text);
                let Some(q) = member.queue.iter_mut().find(|q| q.status == "queued") else {
                    return Ok(None);
                };
                if let Some(history) = handoff {
                    q.text = format!("{history}\n\n当前输入：\n{}", q.text)
                }
                q.status = "sending".into();
                let q = q.clone();
                member.status = "running".into();
                member.error.clear();
                member.activity = "正在连接内核".into();
                if let Some(m) = member.messages.iter_mut().find(|m| m.id == q.id) {
                    m.status = "sending".into()
                }
                let member = member.clone();
                if let Some(t) = w
                    .tasks
                    .iter_mut()
                    .find(|t| Some(&t.id) == q.assignment.as_ref())
                {
                    t.status = "running".into();
                    t.session = member.session.clone();
                    t.turn = q.id.clone()
                }
                Ok(Some((member, q)))
            })
            .expect("persist engine admission");
        let Some((member, q)) = next else {
            std::thread::sleep(Duration::from_millis(250));
            continue;
        };
        let token = id();
        app.tokens.lock().unwrap().insert(token.clone(), aid.into());
        let outcome = run_turn(&app, &member, &q, &token, &rx);
        app.tokens.lock().unwrap().remove(&token);
        app.edit(|w| {
            w.finish(aid, &q, &outcome.body, outcome.status, &outcome.reason);
            Ok(())
        })
        .expect("persist turn and report");
        app.wake_pending();
    }
}
struct Outcome {
    body: String,
    status: &'static str,
    reason: String,
}
fn run_turn(
    app: &App,
    member: &Member,
    q: &Input,
    token: &str,
    rx: &mpsc::Receiver<Control>,
) -> Outcome {
    let mut sent = false;
    let mut body = String::new();
    let mut failure = String::new();
    let mut aborted = false;
    let aid = &member.id;
    let result = (|| -> Result<(), String> {
        let mut p = start(app, member, token)?;
        p.send(json!({"id":"state","type":"get_state"}))?;
        let mut deadline = Some(Instant::now() + Duration::from_secs(25));
        let mut approval_ids = HashMap::new();
        let mut stream = String::new();
        let mut last = Instant::now();
        loop {
            for control in rx.try_iter() {
                match control {
                    Control::Stop(mid) if mid == q.id => {
                        if !sent {
                            aborted = true;
                            return Ok(());
                        }
                        p.send(json!({"id":"stop","type":"abort"}))?;
                        deadline = Some(Instant::now() + Duration::from_secs(12));
                        app.edit(|w| {
                            w.member_mut(aid)?.status = "stopping".into();
                            Ok(())
                        })?;
                    }
                    Control::Approval(key, decision) => {
                        if let Some(original) = approval_ids.remove(&key) {
                            p.send(json!({"type":"extension_ui_response","id":original,"confirmed":decision=="accept","cancelled":decision!="accept"}))?;
                            app.edit(|w| {
                                let a = w.member_mut(aid)?;
                                if let Some(p) = a.approvals.iter_mut().find(|p| p.id == key) {
                                    p.status = decision
                                }
                                Ok(())
                            })?;
                        }
                    }
                    _ => {}
                }
            }
            if deadline.is_some_and(|d| Instant::now() > d) {
                return Err("内核连接或停止超时；请检查执行记录".into());
            }
            let v = match p.events.recv_timeout(Duration::from_millis(100)) {
                Ok(v) => v,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => return Err("内核连接中断；请检查执行记录".into()),
            };
            match v["type"].as_str().unwrap_or_default() {
                "response" if v["id"] == "state" => {
                    if v["success"] != true {
                        return Err(text(&v, "error"));
                    }
                    deadline = None;
                    sent = true;
                    p.send(json!({"type":"prompt","id":q.id,"message":q.text}))?;
                    app.edit(|w| {
                        let a = w.member_mut(aid)?;
                        a.activity = "正在回复".into();
                        Ok(())
                    })?;
                }
                "response" if v["id"] == q.id && v["success"] == false => {
                    sent = false;
                    return Err(text(&v, "error"));
                }
                "response" if v["command"] == "abort" && v["success"] == true && !sent => {
                    aborted = true;
                    return Ok(());
                }
                "message_start" if v["message"]["role"] == "assistant" => {
                    stream.clear();
                }
                "message_update" if v["assistantMessageEvent"]["type"] == "text_delta" => {
                    stream.push_str(&text(&v["assistantMessageEvent"], "delta"));
                    if last.elapsed() > Duration::from_millis(220) {
                        app.edit(|w| {
                            let a = w.member_mut(aid)?;
                            let mid = format!("reply:{}", q.id);
                            if let Some(m) = a.messages.iter_mut().find(|m| m.id == mid) {
                                m.text = format!("{body}{stream}")
                            } else {
                                a.messages.push(Message {
                                    id: mid,
                                    role: "assistant".into(),
                                    text: format!("{body}{stream}"),
                                    status: "streaming".into(),
                                    at: now(),
                                    reply_to: a
                                        .messages
                                        .iter()
                                        .find(|m| m.id == q.id)
                                        .map(|m| m.reply_to.clone())
                                        .unwrap_or_default(),
                                    related_task_id: q.assignment.clone().unwrap_or_default(),
                                    ..Default::default()
                                })
                            }
                            Ok(())
                        })?;
                        last = Instant::now()
                    }
                }
                "message_end" if v["message"]["role"] == "assistant" => {
                    let c = &v["message"]["content"];
                    let txt = c.as_str().map(String::from).unwrap_or_else(|| {
                        c.as_array()
                            .into_iter()
                            .flatten()
                            .filter(|x| x["type"] == "text")
                            .filter_map(|x| x["text"].as_str())
                            .collect::<String>()
                    });
                    if !txt.is_empty() {
                        if !body.is_empty() {
                            body.push('\n')
                        }
                        body.push_str(&txt)
                    }
                    failure = text(&v["message"], "errorMessage");
                }
                "extension_ui_request" => {
                    let key = id();
                    approval_ids.insert(key.clone(), v["id"].clone());
                    let detail = v
                        .get("message")
                        .or(v.get("title"))
                        .and_then(Value::as_str)
                        .unwrap_or("引擎请求确认")
                        .to_string();
                    app.edit(|w| {
                        w.member_mut(aid)?.approvals.push(Approval {
                            id: key,
                            task_id: q.assignment.clone().unwrap_or_default(),
                            method: text(&v, "method"),
                            detail,
                            status: "pending".into(),
                        });
                        Ok(())
                    })?;
                }
                "tool_execution_start" => {
                    app.edit(|w| {
                        w.member_mut(aid)?.activity = format!("正在调用 {}", text(&v, "toolName"));
                        Ok(())
                    })?;
                }
                "agent_settled" => {
                    aborted = v["aborted"] == true;
                    return Ok(());
                }
                _ => {}
            }
        }
    })();
    match result {
        Err(reason) => Outcome {
            status: if sent { "unknown" } else { "failed" },
            reason,
            body,
        },
        Ok(()) if aborted => Outcome {
            status: "cancelled",
            reason: "执行已停止".into(),
            body,
        },
        Ok(()) if !failure.is_empty() => Outcome {
            status: "failed",
            reason: failure,
            body,
        },
        Ok(()) => Outcome {
            status: "review",
            reason: String::new(),
            body,
        },
    }
}
