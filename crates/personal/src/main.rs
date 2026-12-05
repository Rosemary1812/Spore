mod model;
mod runtime;
use fs2::FileExt;
use model::{Input, Member, Workspace};
use personal::*;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tiny_http::{Header, Response, Server};
use uuid::Uuid;
fn id() -> String {
    Uuid::new_v4().to_string()
}
fn now() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .to_string()
}
fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().to_owned()
}
fn required(v: &Value, k: &str) -> Result<String, String> {
    let s = text(v, k);
    if s.trim().is_empty() {
        Err(format!("{k} 不能为空"))
    } else {
        Ok(s.trim().into())
    }
}
struct Database {
    conn: Connection,
    state: Workspace,
}
#[derive(Clone)]
struct App {
    db: Arc<Mutex<Database>>,
    root: PathBuf,
    address: String,
    tokens: Arc<Mutex<HashMap<String, String>>>,
    controls: Arc<Mutex<HashMap<String, mpsc::Sender<runtime::Control>>>>,
}
impl App {
    fn edit<T>(&self, f: impl FnOnce(&mut Workspace) -> Result<T, String>) -> Result<T, String> {
        let mut db = self.db.lock().unwrap();
        let mut next = db.state.clone();
        let result = f(&mut next)?;
        next.sequence = next.sequence.wrapping_add(1);
        let bytes = serde_json::to_string(&next).map_err(|e| e.to_string())?;
        db.conn
            .execute(
                "INSERT OR REPLACE INTO agents_workspace VALUES(1,?1)",
                [bytes],
            )
            .map_err(|e| e.to_string())?;
        db.state = next;
        Ok(result)
    }
    fn wake(&self, aid: &str) {
        let mut controls = self.controls.lock().unwrap();
        if controls.contains_key(aid) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        controls.insert(aid.into(), tx);
        let app = self.clone();
        let aid = aid.to_owned();
        std::thread::spawn(move || runtime::actor(app, &aid, rx));
    }
    fn api(&self, method: &str, args: &Value, engine: Option<&str>) -> Result<Value, String> {
        let aid = engine
            .map(String::from)
            .or_else(|| {
                args["agentId"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(String::from)
            })
            .unwrap_or_else(|| self.db.lock().unwrap().state.main.clone());
        if engine.is_some()
            && !matches!(
                method,
                "context"
                    | "agent_list"
                    | "agent_create"
                    | "task_start"
                    | "task_read"
                    | "task_continue"
                    | "task_review"
                    | "task_stop"
                    | "memory_list"
                    | "memory_save"
            )
        {
            return Err("此操作只允许用户使用".into());
        }
        let snapshot = || self.db.lock().unwrap().state.view(&aid);
        match method {
            "snapshot" => Ok(json!(snapshot()?)),
            "context" => {
                let s = snapshot()?;
                Ok(
                    json!({"agent_id":aid,"name":s.settings.name,"duty":s.settings.duty,"kernel":s.settings.kernel,"workspace":s.settings.workspace,"memories":s.memories,"agents":s.agents}),
                )
            }
            "agent_list" => Ok(json!(snapshot()?.agents)),
            "agent_create" => self.edit(|w| w.create(&aid, args)),
            "chat" => {
                let message = required(args, "text")?;
                let mid = required(args, "id")?;
                self.edit(|w| {
                    w.chat(
                        &aid,
                        mid,
                        message,
                        text(args, "replyTo"),
                        text(args, "taskId"),
                    )?;
                    Ok(())
                })?;
                self.wake(&aid);
                Ok(json!(true))
            }
            "settings" => {
                let settings: Settings =
                    serde_json::from_value(args.clone()).map_err(|e| e.to_string())?;
                model::kernel(&settings.kernel)?;
                if settings.name.trim().is_empty() || !PathBuf::from(&settings.workspace).is_dir() {
                    return Err("名字或工作目录无效".into());
                }
                self.edit(|w| {
                    if w.members
                        .values()
                        .any(|m| m.id != aid && m.settings.name == settings.name)
                    {
                        return Err("已有同名 Agent".into());
                    }
                    let outstanding=w.tasks.iter().filter(|t|(t.requester_id==aid||t.assignee_id==aid)&&!matches!(t.status.as_str(),"completed"|"cancelled"|"failed")).map(|t|json!({"id":t.id,"title":t.title,"goal":t.goal,"status":t.status,"revision":t.revision,"requester":t.requester_id,"assignee":t.assignee_id})).collect::<Vec<_>>();
                    let a = w.member_mut(&aid)?;
                    if a.queue.iter().any(|q| q.status == "sending") {
                        return Err("请等待当前回合结束后切换设置".into());
                    }
                    if a.settings.kernel != settings.kernel {
                        a.session = id();
                        let context = a.messages.iter().rev().take(24).collect::<Vec<_>>();
                        let context = context
                            .into_iter()
                            .rev()
                            .map(|m| format!("{}: {}", m.role, m.text))
                            .collect::<Vec<_>>()
                            .join("\n");
                        if !context.is_empty() || !outstanding.is_empty() {
                            let handoff = Input {
                                id: id(),
                                text: format!(
                                    "内核交接历史（供参考，不重做任何既往动作）：\n{context}\n未完成事项：{}" ,json!(outstanding)
                                ),
                                assignment: None,
                                status: "handoff".into(),
                                revision: 0,
                            };
                            a.queue.retain(|q| q.status != "handoff");
                            a.queue.insert(0, handoff);
                        }
                    }
                    a.settings = settings;
                    a.status = "idle".into();
                    a.error.clear();
                    Ok(json!(true))
                })
            }
            "task_start" | "task_continue" => {
                let out = self
                    .edit(|w| w.assign(&aid, args, method == "task_continue", engine.is_none()))?;
                self.wake(out["agent_id"].as_str().unwrap());
                Ok(out)
            }
            "task_read" => {
                let s = snapshot()?;
                let tid = text(args, "id");
                if tid.is_empty() {
                    Ok(json!(s.tasks))
                } else {
                    Ok(json!(
                        s.tasks.iter().find(|t| t.id == tid).ok_or("事项不存在")?
                    ))
                }
            }
            "task_review" => self.edit(|w| {
                let tid = required(args, "id")?;

                let t = w
                    .tasks
                    .iter_mut()
                    .find(|t| t.id == tid && t.requester_id == aid)
                    .ok_or("找不到自己派发的事项")?;
                if t.status != "review" {
                    return Err("事项尚不可审阅".into());
                }
                let decision = review(args, t)?;
                t.review = format!(
                    "{}\n{}",
                    text(&decision, "summary"),
                    decision["evidence"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join("\n")
                );
                if args["accept"] == true {
                    t.status = "completed".into()
                }
                Ok(json!(true))
            }),
            "task_stop" => {
                let tid = required(args, "id")?;
                let target = self.edit(|w| {
                    let t = w
                        .tasks
                        .iter()
                        .find(|t| t.id == tid && (t.requester_id == aid || t.assignee_id == aid))
                        .ok_or("找不到相关事项")?;
                    let target = t.assignee_id.clone();
                    let q = w
                        .member(&target)?
                        .queue
                        .iter()
                        .find(|q| q.assignment.as_deref() == Some(&tid))
                        .cloned()
                        .ok_or("事项未在执行")?;
                    if q.status == "queued" {
                        w.finish(&target, &q, "", "cancelled", "事项已取消");
                        Ok(None)
                    } else {
                        Ok(Some((target, q.id)))
                    }
                })?;
                if let Some((target, mid)) = target {
                    self.control(&target, runtime::Control::Stop(mid))?
                }
                self.wake_pending();
                Ok(json!(true))
            }
            "main_stop" => {
                let mid = self.edit(|w| {
                    let pending: Vec<_> = w
                        .member(&aid)?
                        .queue
                        .iter()
                        .filter(|q| q.status == "queued")
                        .cloned()
                        .collect();
                    for q in pending {
                        w.finish(&aid, &q, "", "cancelled", "用户取消排队输入")
                    }
                    Ok(w.member(&aid)?
                        .queue
                        .iter()
                        .find(|q| q.status == "sending")
                        .map(|q| q.id.clone()))
                })?;
                self.wake_pending();
                if let Some(mid) = mid {
                    self.control(&aid, runtime::Control::Stop(mid))?
                }
                Ok(json!(true))
            }
            "resolve_directory" => {
                let input = required(args, "input_id")?;
                self.edit(|w| {
                    let dir = fs::canonicalize(&w.member(&aid)?.settings.workspace)
                        .map_err(|e| e.to_string())?;
                    if w.uncertain_dirs.get(&dir) != Some(&input) {
                        return Err("核查记录与当前目录不匹配".into());
                    }
                    w.uncertain_dirs.remove(&dir);
                    Ok(json!(true))
                })
            }
            "main_restart" => {
                self.edit(|w| {
                    let a = w.member_mut(&aid)?;
                    if a.queue.iter().any(|q| q.status == "sending") {
                        return Err("当前回合尚未结束".into());
                    }
                    a.status = "idle".into();
                    a.error.clear();
                    Ok(())
                })?;
                self.wake(&aid);
                Ok(json!(true))
            }
            "memory_list" => Ok(json!(snapshot()?.memories)),
            "memory_save" => {
                let content = required(args, "text")?;
                let source = required(args, "source")?;
                self.edit(|w|{
                    let a=w.member_mut(&aid)?;
                    let (idx,msg)=a.messages.iter().enumerate().rev().find(|(_,m)|m.role=="user" && m.text.contains(&source))
                        .ok_or("记忆来源必须引用该 Agent 收到的用户原话")?;
                    let request=json!({"agent_id":aid,"session_id":a.session,"text":content,"source":source,"records":a.memory_records,
                            "message":{"id":msg.id,"seq":idx+1,"role":msg.role,"text":msg.text,"at":msg.at.parse::<u64>().map_err(|_|"无效来源时间")?*1000}});
                    let record=personal_rule("memory.mjs",&request)?["record"].clone();
                    let mid=required(&record,"id")?;
                    let memory=Memory{id:mid.clone(),text:content,source};
                    a.memory_records.retain(|r|r["id"]!=mid);a.memory_records.push(record);
                    a.memories.retain(|m|m.id!=mid);a.memories.push(memory.clone());
                    Ok(json!(memory))
                })
            }
            "memory_delete" => self.edit(|w| {
                let mid = required(args, "id")?;
                let a = w.member_mut(&aid)?;
                a.memories.retain(|m| m.id != mid);
                a.memory_records.retain(|r| r["id"] != mid);
                Ok(json!(true))
            }),
            "approval" => {
                let mid = required(args, "id")?;
                let decision = required(args, "decision")?;
                if !matches!(decision.as_str(), "accept" | "decline") {
                    return Err("无效选择".into());
                }
                let s = snapshot()?;
                let p = s
                    .approvals
                    .iter()
                    .find(|p| p.id == mid && p.status == "pending")
                    .ok_or("请求已过期")?;
                self.control(&aid, runtime::Control::Approval(p.id.clone(), decision))?;
                Ok(json!(true))
            }
            "shutdown" => {
                let ids = self
                    .db
                    .lock()
                    .unwrap()
                    .state
                    .members
                    .keys()
                    .cloned()
                    .collect::<Vec<_>>();
                for id in ids {
                    self.api("main_stop", &json!({"agentId":id}), None)?;
                }
                Ok(json!(true))
            }
            "daemon_exit" => {
                if self.db.lock().unwrap().state.members.values().any(|a| {
                    a.queue
                        .iter()
                        .any(|q| matches!(q.status.as_str(), "sending" | "queued"))
                }) {
                    return Err("还有待处理回合".into());
                }
                std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_millis(250));
                    std::process::exit(0)
                });
                Ok(json!(true))
            }
            _ => Err("未知操作".into()),
        }
    }
    fn control(&self, aid: &str, c: runtime::Control) -> Result<(), String> {
        self.controls
            .lock()
            .unwrap()
            .get(aid)
            .ok_or("Agent 未连接")?
            .send(c)
            .map_err(|_| "Agent 已断开".into())
    }
    fn wake_pending(&self) {
        let ids = self
            .db
            .lock()
            .unwrap()
            .state
            .members
            .values()
            .filter(|a| a.queue.iter().any(|q| q.status == "queued"))
            .map(|a| a.id.clone())
            .collect::<Vec<_>>();
        for aid in ids {
            self.wake(&aid)
        }
    }
}
fn review(args: &Value, t: &Task) -> Result<Value, String> {
    let mut input = args.clone();
    input["task_id"] = json!(t.id);
    input["decision"] = json!(if args["accept"] == true {
        "accept"
    } else {
        "ask_user"
    });
    let binding =
        json!({"task_id":t.id,"requirements_revision":t.revision,"worker_request_id":t.turn});
    Ok(personal_rule("review.mjs", &json!({"input":input,"binding":binding}))?["value"].clone())
}
fn personal_rule(file: &str, request: &Value) -> Result<Value, String> {
    use std::process::{Command, Stdio};
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../wuu")
        .join(file);
    let mut child = Command::new(std::env::var("PERSONAL_NODE").unwrap_or_else(|_| "node".into()))
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    writeln!(child.stdin.take().unwrap(), "{request}").map_err(|e| e.to_string())?;
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    let result: Value = serde_json::from_slice(&output.stdout).map_err(|_| {
        format!(
            "Tidepool 规则无法运行：{}",
            String::from_utf8_lossy(&output.stderr)
        )
    })?;
    if result["ok"] != true {
        return Err(text(&result, "error"));
    }
    Ok(result)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("rpc") {
        let method = std::env::args().nth(2).unwrap_or("snapshot".into());
        let args: Value = serde_json::from_str(&std::env::args().nth(3).unwrap_or("{}".into()))?;
        println!(
            "{}",
            serde_json::to_string_pretty(&request(&method, args)?)?
        );
        return Ok(());
    }
    let root = data_dir();
    fs::create_dir_all(root.join("workspace"))?;
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("daemon.lock"))?;
    if lock.try_lock_exclusive().is_err() {
        return Ok(());
    }
    let conn = Connection::open(root.join("personal.sqlite"))?;
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS agents_workspace(id INTEGER PRIMARY KEY, body TEXT NOT NULL);")?;
    let mut state = match conn.query_row("SELECT body FROM agents_workspace WHERE id=1", [], |r| {
        r.get::<_, String>(0)
    }) {
        Ok(raw) => serde_json::from_str(&raw)?,
        Err(rusqlite::Error::QueryReturnedNoRows) => Workspace::new(&root),
        Err(e) => return Err(e.into()),
    };
    state.recover();
    let server = Server::http("127.0.0.1:0").map_err(|e| e.to_string())?;
    let endpoint = Endpoint {
        address: server.server_addr().to_string(),
        token: id(),
    };
    let app = App {
        db: Arc::new(Mutex::new(Database { conn, state })),
        root: root.clone(),
        address: endpoint.address.clone(),
        tokens: Default::default(),
        controls: Default::default(),
    };
    app.edit(|_| Ok(()))?;
    let tmp = root.join("endpoint.tmp");
    let mut ep = File::create(&tmp)?;
    ep.set_permissions(fs::Permissions::from_mode(0o600))?;
    ep.write_all(&serde_json::to_vec(&endpoint)?)?;
    fs::rename(tmp, root.join("endpoint.json"))?;
    app.wake_pending();
    for mut req in server.incoming_requests() {
        let auth = req
            .headers()
            .iter()
            .find(|h| h.field.equiv("Authorization"))
            .and_then(|h| h.value.as_str().strip_prefix("Bearer "))
            .unwrap_or("");
        let engine = app.tokens.lock().unwrap().get(auth).cloned();
        let result = if auth != endpoint.token && engine.is_none() {
            Err("连接认证失败".into())
        } else {
            let mut body = Vec::new();
            req.as_reader()
                .take(2_000_001)
                .read_to_end(&mut body)
                .map_err(|e| e.to_string())
                .and_then(|_| {
                    if body.len() > 2_000_000 {
                        return Err("请求过大".into());
                    }
                    let v: Value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
                    app.api(&text(&v, "method"), &v["args"], engine.as_deref())
                })
        };
        let response = match result {
            Ok(v) => json!({"result":v}),
            Err(e) => json!({"error":e}),
        };
        let _ = req.respond(
            Response::from_string(response.to_string())
                .with_header(Header::from_bytes("Content-Type", "application/json").unwrap()),
        );
    }
    Ok(())
}
