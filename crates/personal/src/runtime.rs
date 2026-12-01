use super::*;
use std::{
    io::{BufRead, BufReader},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::{Duration, Instant},
};

pub enum Control {
    Stop,
    Restart,
    Shutdown,
    Approval(String, String),
}
struct Engine {
    child: Child,
    input: ChildStdin,
    output: Receiver<Value>,
}
impl Engine {
    fn spawn(mut command: Command, log: PathBuf) -> Result<Self, String> {
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
            .map_err(|e| e.to_string())?;
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(log)
            .spawn()
            .map_err(|e| e.to_string())?;
        let input = child.stdin.take().ok_or("无法打开引擎输入")?;
        let output = child.stdout.take().ok_or("无法打开引擎输出")?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                match line {
                    Ok(line) => {
                        if let Ok(v) = serde_json::from_str(&line) {
                            if tx.send(v).is_err() {
                                break;
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            child,
            input,
            output: rx,
        })
    }
    fn send(&mut self, v: Value) -> Result<(), String> {
        writeln!(self.input, "{v}")
            .and_then(|_| self.input.flush())
            .map_err(|e| e.to_string())
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
fn content(message: &Value) -> String {
    if let Some(s) = message["content"].as_str() {
        return s.into();
    }
    message["content"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|b| b["type"] == "text")
                .filter_map(|b| b["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}
fn start_pi(app: &App) -> Result<Engine, String> {
    let s = app.snapshot();
    let mut cmd = Command::new(&s.settings.pi_path);
    let extension = std::env::var_os("PERSONAL_EXTENSION")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../extensions/coordinator.mjs")
        });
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
        &s.pi_session,
        "--session-dir",
    ])
    .arg(app.root.join("sessions"))
    .arg("--extension")
    .arg(extension)
    .env(
        "PERSONAL_ENDPOINT",
        format!("http://{}/rpc", app.engine_endpoint.address),
    )
    .env("PERSONAL_ENGINE_TOKEN", &app.engine_endpoint.token)
    .current_dir(app.root.join("workspace"));
    if s.settings.provider == "openai-codex" && app.root.join("pi-profile/models.json").exists() {
        cmd.env("PI_CODING_AGENT_DIR", app.root.join("pi-profile"));
    }
    if !s.settings.provider.is_empty() && !s.settings.model.is_empty() {
        cmd.args([
            "--provider",
            &s.settings.provider,
            "--model",
            &s.settings.model,
        ]);
    }
    let mut engine = Engine::spawn(cmd, app.root.join("pi.log"))?;
    engine.send(json!({"id":"state","type":"get_state"}))?;
    Ok(engine)
}
pub fn coordinator(app: App, control: Receiver<Control>) {
    let mut engine = None;
    let mut busy = false;
    let mut ready = false;
    let mut current = String::new();
    let mut assistant = String::new();
    let mut live = String::new();
    let mut last_flush = Instant::now();
    let mut stopped = false;
    let mut connecting: Option<Instant> = None;
    let mut stopping: Option<Instant> = None;
    loop {
        if engine.is_none() && !stopped {
            match start_pi(&app) {
                Ok(p) => {
                    engine = Some(p);
                    connecting = Some(Instant::now());
                    ready = false;
                    app.change(|d| {
                        d.snapshot.main_status = "connecting".into();
                        d.snapshot.error.clear()
                    });
                }
                Err(e) => {
                    stopped = true;
                    app.change(|d| {
                        d.snapshot.main_status = "error".into();
                        d.snapshot.error = e;
                    });
                }
            }
        }
        while let Ok(c) = control.try_recv() {
            match c {
                Control::Shutdown => return,
                Control::Restart => {
                    // Persist uncertainty before dropping the old process; never replay its input.
                    app.interrupt_main(
                        "正在重新连接，未确认的输入不会自动重发。",
                        &assistant,
                        &live,
                    );
                    engine = None;
                    busy = false;
                    stopped = false;
                    ready = false;
                    connecting = None;
                    stopping = None;
                    current.clear();
                    assistant.clear();
                    live.clear();
                }
                Control::Stop => {
                    stopping.get_or_insert_with(Instant::now);
                    if let Some(p) = engine.as_mut() {
                        let _ = p.send(json!({"type":"clear_queue"}));
                        let _ = p.send(json!({"id":"stop","type":"abort"}));
                    }
                    app.change(|d| {
                        d.snapshot.main_status = "stopping".into();
                        for q in &mut d.pending {
                            if q.status == "queued" {
                                q.status = "cancelled".into()
                            }
                        }
                        for m in &mut d.snapshot.messages {
                            if m.status == "queued" {
                                m.status = "cancelled".into()
                            }
                        }
                    });
                }
                Control::Approval(..) => {}
            }
        }
        let timeout = if stopping.is_some_and(|at| at.elapsed() >= Duration::from_secs(10)) {
            Some("主助手未确认停止，连接已关闭。未确认的输入不会重发，请重新连接。")
        } else if connecting.is_some_and(|at| at.elapsed() >= Duration::from_secs(15)) {
            Some("主助手连接超时，请检查程序与模型设置后重新连接。")
        } else {
            None
        };
        if let Some(reason) = timeout {
            app.interrupt_main(reason, &assistant, &live);
            engine = None;
            busy = false;
            ready = false;
            stopped = true;
            connecting = None;
            stopping = None;
        }
        let queued = {
            let db = app.db.lock().unwrap();
            db.data.pending.iter().any(|q| q.status == "queued")
        };
        if ready && !busy && stopping.is_none() && queued {
            let pending = app.change(|d| {
                let q = d.pending.iter_mut().find(|p| p.status == "queued")?;
                q.status = "sending".into();
                let q = q.clone();
                d.snapshot.main_status = "running".into();
                d.snapshot.error.clear();
                if let Some(m) = d.snapshot.messages.iter_mut().find(|m| m.id == q.id) {
                    m.status = "sending".into()
                }
                Some(q)
            });
            if let Some(q) = pending {
                current = q.id.clone();
                assistant.clear();
                live.clear();
                busy = true;
                if let Some(p) = engine.as_mut() {
                    if let Err(e) = p.send(json!({"id":q.id,"type":"prompt","message":q.text})) {
                        app.interrupt_main(&e, &assistant, &live);
                        engine = None;
                        stopped = true;
                        ready = false;
                        busy = false;
                    }
                }
            }
        }
        let Some(p) = engine.as_mut() else {
            std::thread::sleep(Duration::from_millis(150));
            continue;
        };
        match p.output.recv_timeout(Duration::from_millis(100)) {
            Ok(v) => match text(&v, "type").as_str() {
                "response" => {
                    if v["id"] == "state" {
                        connecting = None;
                        ready = v["success"] == true;
                        app.change(|d| {
                            d.snapshot.main_status = if stopping.is_some() {
                                "stopping"
                            } else if ready {
                                "idle"
                            } else {
                                "error"
                            }
                            .into();
                            if !ready {
                                d.snapshot.error = text(&v, "error");
                            } else if let Some(model) = v["data"]["model"].as_object() {
                                d.snapshot.activity = format!(
                                    "{} / {}",
                                    model
                                        .get("provider")
                                        .and_then(Value::as_str)
                                        .unwrap_or("Pi"),
                                    model.get("id").and_then(Value::as_str).unwrap_or("")
                                );
                            }
                        });
                    } else if v["command"] == "prompt" {
                        if v["success"] == false {
                            busy = false;
                            app.change(|d| {
                                d.snapshot.main_status = "error".into();
                                d.snapshot.error = text(&v, "error");
                                if let Some(q) = d.pending.iter_mut().find(|q| q.id == current) {
                                    q.status = "failed".into()
                                }
                                if let Some(m) =
                                    d.snapshot.messages.iter_mut().find(|m| m.id == current)
                                {
                                    m.status = "failed".into()
                                }
                            });
                        } else {
                            app.change(|d| {
                                if let Some(m) =
                                    d.snapshot.messages.iter_mut().find(|m| m.id == current)
                                {
                                    m.status = "sent".into()
                                }
                            });
                            if v["data"]["disposition"] == "handled" {
                                busy = false;
                                app.change(|d| {
                                    d.snapshot.main_status = "idle".into();
                                    if let Some(q) = d.pending.iter_mut().find(|q| q.id == current)
                                    {
                                        q.status = "delivered".into()
                                    }
                                });
                            }
                        }
                    } else if v["command"] == "abort" && !busy {
                        stopping = None;
                        app.change(|d| d.snapshot.main_status = "idle".into());
                    }
                }
                "message_start" => {
                    if v["message"]["role"] == "assistant" {
                        assistant = id();
                        live.clear();
                        app.change(|d| {
                            let reply_to = d
                                .snapshot
                                .messages
                                .iter()
                                .find(|m| m.id == current)
                                .map(|m| m.reply_to.clone())
                                .unwrap_or_default();
                            d.snapshot.messages.push(Message {
                                id: assistant.clone(),
                                role: "assistant".into(),
                                text: String::new(),
                                status: "streaming".into(),
                                at: now(),
                                reply_to,
                            })
                        });
                    }
                }
                "message_update" => {
                    if v["assistantMessageEvent"]["type"] == "text_delta" {
                        live.push_str(&text(&v["assistantMessageEvent"], "delta"));
                    }
                }
                "message_end" => {
                    if v["message"]["role"] == "assistant" {
                        let body = content(&v["message"]);
                        let error = text(&v["message"], "errorMessage");
                        app.change(|d| {
                            if let Some(m) =
                                d.snapshot.messages.iter_mut().find(|m| m.id == assistant)
                            {
                                m.text = body.clone();
                                m.status = if error.is_empty() { "sent" } else { "failed" }.into();
                            }
                            if !error.is_empty() {
                                d.snapshot.error = error;
                            }
                        });
                        live = body;
                    }
                }
                "tool_execution_start" => {
                    app.change(|d| {
                        d.snapshot.activity = format!("正在处理 {}", text(&v, "toolName"))
                    });
                }
                "agent_settled" => {
                    busy = false;
                    stopping = None;
                    app.change(|d| {
                        d.snapshot.main_status = if d.snapshot.error.is_empty() {
                            "idle"
                        } else {
                            "error"
                        }
                        .into();
                        d.snapshot.activity.clear();
                        if let Some(q) = d.pending.iter_mut().find(|q| q.id == current) {
                            q.status = if v["aborted"] == true {
                                "cancelled"
                            } else {
                                "delivered"
                            }
                            .into();
                        }
                        for m in &mut d.snapshot.messages {
                            if m.status == "streaming" {
                                m.status = "interrupted".into()
                            }
                        }
                    });
                }
                "extension_ui_request" => {
                    // Coordinator exposes only its own tools; unsupported dialogs fail closed.
                    let _=p.send(json!({"type":"extension_ui_response","id":v["id"],"confirmed":false,"cancelled":true}));
                }
                _ => {}
            },
            Err(RecvTimeoutError::Disconnected) => {
                engine = None;
                ready = false;
                busy = false;
                stopped = true;
                connecting = None;
                stopping = None;
                app.interrupt_main(
                    "Pi 进程已断开。未确认的输入不会自动重发，请重新连接。",
                    &assistant,
                    &live,
                );
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        if busy && !assistant.is_empty() && last_flush.elapsed() > Duration::from_millis(250) {
            last_flush = Instant::now();
            app.change(|d| {
                if let Some(m) = d
                    .snapshot
                    .messages
                    .iter_mut()
                    .find(|m| m.id == assistant && m.status == "streaming")
                {
                    m.text = live.clone();
                }
            });
        }
    }
}
fn rpc(engine: &mut Engine, id: &str, method: &str, params: Value) -> Result<(), String> {
    engine.send(json!({"id":id,"method":method,"params":params}))
}
pub fn worker(app: &App, task: &Task, control: Receiver<Control>) -> Result<(), String> {
    let mut cmd = Command::new(app.snapshot().settings.codex_path);
    cmd.args(["app-server", "--listen", "stdio://"])
        .current_dir(&task.cwd);
    let mut engine = Engine::spawn(cmd, app.root.join(format!("codex-{}.log", task.id)))?;
    rpc(
        &mut engine,
        "init",
        "initialize",
        json!({"clientInfo":{"name":"personal_nsh","version":"0.1.0"},"capabilities":{"experimentalApi":false}}),
    )?;
    let mut turn = String::new();
    let mut thread = task.session.clone();
    let mut output = String::new();
    let mut trace = task.trace.clone();
    let mut last_flush = Instant::now();
    let started = Instant::now();
    let mut stopping: Option<Instant> = None;
    let mut approvals: HashMap<String, Value> = HashMap::new();
    loop {
        while let Ok(c) = control.try_recv() {
            match c {
                Control::Stop => {
                    if !turn.is_empty() {
                        rpc(
                            &mut engine,
                            "interrupt",
                            "turn/interrupt",
                            json!({"threadId":thread,"turnId":turn}),
                        )?;
                        stopping = Some(Instant::now());
                    } else {
                        app.change(|d| {
                            let unconfirmed = d.unconfirmed_turns.contains(&task.id);
                            if let Some(t) = d.snapshot.tasks.iter_mut().find(|t| t.id == task.id) {
                                t.status = if unconfirmed { "unknown" } else { "cancelled" }.into();
                                if unconfirmed { t.error = "执行请求已发送，但未取得回合编号；停止未获确认，请核查原会话。".into(); }
                            }
                        });
                        return Ok(());
                    }
                }
                Control::Approval(a, decision) => {
                    let rid = approvals.remove(&a).ok_or("审批已失效")?;
                    engine.send(json!({"id":rid,"result":{"decision":decision}}))?;
                    app.task_change(&task.id, |t| t.status = "running".into());
                }
                Control::Restart | Control::Shutdown => {}
            }
        }
        if turn.is_empty() && started.elapsed() > Duration::from_secs(60) {
            return Err("Codex 启动超时".into());
        }
        if stopping.is_some_and(|at| at.elapsed() > Duration::from_secs(30)) {
            return Err("中断尚未确认，保留原会话供核查".into());
        }
        match engine.output.recv_timeout(Duration::from_millis(100)) {
            Ok(v) => {
                if v.get("id").is_some() && v.get("method").is_none() {
                    if let Some(e) = v.get("error") {
                        return Err(format!("Codex: {e}"));
                    }
                    match v["id"].as_str().unwrap_or("") {
                        "init" => {
                            engine.send(json!({"method":"initialized","params":{}}))?;
                            let mut params = json!({"cwd":task.cwd,"approvalPolicy":"on-request","approvalsReviewer":"user","sandbox":"workspace-write","developerInstructions":"你是 Personal 的执行者。只处理当前事项，汇报修改、验证结果和未解决问题。不要代替用户批准权限。"});
                            let method = if thread.is_empty() {
                                "thread/start"
                            } else {
                                params["threadId"] = json!(thread);
                                "thread/resume"
                            };
                            rpc(&mut engine, "thread", method, params)?;
                        }
                        "thread" => {
                            thread = text(&v["result"]["thread"], "id");
                            if thread.is_empty() {
                                return Err("Codex 未返回会话编号".into());
                            }
                            app.task_change(&task.id, |t| t.session = thread.clone());
                            app.change(|d| {
                                d.unconfirmed_turns.insert(task.id.clone());
                            });
                            rpc(
                                &mut engine,
                                "turn",
                                "turn/start",
                                json!({"threadId":thread,"input":[{"type":"text","text":task.goal}],"effort":"low"}),
                            )?;
                        }
                        "turn" => {
                            turn = text(&v["result"]["turn"], "id");
                            app.task_change(&task.id, |t| {
                                t.turn = turn.clone();
                                t.status = "running".into()
                            });
                        }
                        _ => {}
                    }
                } else if v.get("id").is_some() && v.get("method").is_some() {
                    let method = text(&v, "method");
                    if method == "item/commandExecution/requestApproval"
                        || method == "item/fileChange/requestApproval"
                    {
                        let aid = id();
                        approvals.insert(aid.clone(), v["id"].clone());
                        app.change(|d| {
                            d.snapshot.approvals.push(Approval {
                                id: aid,
                                task_id: task.id.clone(),
                                method,
                                detail: serde_json::to_string_pretty(&v["params"])
                                    .unwrap_or_default(),
                                status: "pending".into(),
                            });
                            if let Some(t) = d.snapshot.tasks.iter_mut().find(|t| t.id == task.id) {
                                t.status = "approval".into()
                            }
                        });
                    } else {
                        engine.send(json!({"id":v["id"],"error":{"code":-32601,"message":"Personal preview does not support this request; no permission granted"}}))?;
                        trace.push_str(&format!("\n暂不支持的交互：{method}\n"));
                    }
                } else {
                    let params = &v["params"];
                    match text(&v, "method").as_str() {
                        "turn/started" => {
                            turn = text(&params["turn"], "id");
                            app.task_change(&task.id, |t| {
                                t.turn = turn.clone();
                                t.status = "running".into()
                            });
                        }
                        "item/agentMessage/delta" => {
                            output.push_str(&text(params, "delta"));
                        }
                        "item/commandExecution/outputDelta" => {
                            trace.push_str(&text(params, "delta"))
                        }
                        "item/started" => {
                            let item = &params["item"];
                            trace.push_str(&format!(
                                "\n[{}] {}\n",
                                text(item, "type"),
                                text(item, "command")
                            ));
                        }
                        "item/completed" => {
                            let item = &params["item"];
                            if item["type"] == "agentMessage" {
                                output = text(item, "text");
                            } else {
                                trace.push_str(&format!(
                                    "\n{}\n",
                                    serde_json::to_string(item).unwrap_or_default()
                                ));
                            }
                        }
                        "turn/completed" => {
                            let status = text(&params["turn"], "status");
                            let error = params["turn"]["error"].clone();
                            app.change(|d| {
                                d.unconfirmed_turns.remove(&task.id);
                                let Some(t) = d.snapshot.tasks.iter_mut().find(|t| t.id == task.id)
                                else {
                                    return;
                                };
                                t.result = output;
                                t.trace = trace;
                                t.status = match status.as_str() {
                                    "completed" => "review",
                                    "interrupted" => "cancelled",
                                    _ => "failed",
                                }
                                .into();
                                if !error.is_null() {
                                    t.error = error.to_string();
                                }
                            });
                            return Ok(());
                        }
                        "error" => {
                            trace.push_str(&format!("\n{params}\n"));
                        }
                        _ => {}
                    }
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Err("Codex 连接断开，未重发任务".into()),
            Err(RecvTimeoutError::Timeout) => {}
        }
        if last_flush.elapsed() > Duration::from_millis(300) {
            last_flush = Instant::now();
            if trace.len() > 150_000 {
                trace = trace
                    .chars()
                    .rev()
                    .take(100_000)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
            }
            app.task_change(&task.id, |t| {
                t.result = output.clone();
                t.trace = trace.clone()
            });
        }
    }
}
