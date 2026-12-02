use nsh_core::prelude::*;
use personal::{Settings, Snapshot, request};
use serde_json::{Value, json};
async fn call(method: &'static str, args: Value) -> Result<(), String> {
    blocking(move || request(method, args).map(|_| ()))
        .await
        .map_err(|e| e.to_string())?
}
/// Native access to the local Personal coordinator.
#[module]
pub struct Personal;
#[module]
impl Personal {
    /// Start the bundled coordinator when the native app is opened directly.
    pub async fn start() -> Result<(), String> {
        blocking(|| {
            let executable = std::env::current_exe().map_err(|e| e.to_string())?;
            let bin = executable.parent().ok_or("找不到客户端目录")?;
            let daemon = bin.join("personal-daemon");
            if !daemon.is_file() || request("snapshot", json!({})).is_ok() {
                return Ok(());
            }
            let root = personal::data_dir();
            std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
            let resources = bin.parent().ok_or("找不到应用资源")?.join("Resources");
            let models = root.join("pi-profile/models.json");
            if models.exists() {
                let mut config: Value = serde_json::from_slice(
                    &std::fs::read(&models).map_err(|e| e.to_string())?,
                ).map_err(|e| e.to_string())?;
                let helper = resources.join("codex-access.py");
                config["providers"]["openai-codex"]["apiKey"] = json!(format!(
                    "!python3 '{}'", helper.to_string_lossy().replace('\'', "'\\''")
                ));
                std::fs::write(models, serde_json::to_vec(&config).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            }
            let home = std::env::var("HOME").unwrap_or_default();
            let path = format!("{home}/.local/share/fnm/aliases/default/bin:{home}/.local/share/fnm/node-versions/v22.23.2/installation/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:{}", std::env::var("PATH").unwrap_or_default());
            let log = std::fs::OpenOptions::new().create(true).append(true)
                .open(root.join("daemon.log")).map_err(|e| e.to_string())?;
            std::process::Command::new(daemon)
                .env("PATH", path)
                .env("PERSONAL_EXTENSION", resources.join("coordinator.mjs"))
                .stdin(std::process::Stdio::null())
                .stderr(log.try_clone().map_err(|e| e.to_string())?)
                .stdout(log)
                .spawn().map_err(|e| e.to_string())?;
            Ok(())
        }).await.map_err(|e| e.to_string())?
    }
    /// Read the persisted state through the local daemon.
    pub async fn snapshot(agent_id: String) -> Result<Snapshot, String> {
        blocking(move || {
            serde_json::from_value(request("snapshot", json!({"agentId":agent_id}))?).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }
    /// Create a stable id before submitting input.
    pub fn new_id() -> String {
        uuid::Uuid::new_v4().to_string()
    }
    /// Queue user input with a stable id and optional quote identity.
    pub async fn send(agent_id: String, id: String, text: String, reply_to: String) -> Result<(), String> {
        call("chat", json!({"agentId":agent_id,"id":id,"text":text,"replyTo":reply_to})).await
    }
    /// Interrupt the coordinator and cancel its pending inputs.
    pub async fn stop(agent_id: String) -> Result<(), String> {
        call("main_stop", json!({"agentId":agent_id})).await
    }
    /// Replace the coordinator connection without replaying unconfirmed inputs.
    pub async fn reconnect(agent_id: String) -> Result<(), String> {
        call("main_restart", json!({"agentId":agent_id})).await
    }
    /// Persist settings and reconnect the idle coordinator.
    pub async fn save_settings(agent_id: String, settings: Settings) -> Result<(), String> {
        let mut args = json!(settings);
        args["agentId"] = json!(agent_id);
        call("settings", args).await
    }
    /// Request interruption of the current native Codex turn.
    pub async fn stop_task(agent_id: String, id: String) -> Result<(), String> {
        call("task_stop", json!({"agentId":agent_id,"id":id})).await
    }
    /// Append a requirement revision to the same Codex thread.
    pub async fn continue_task(agent_id: String, id: String, goal: String) -> Result<(), String> {
        call("task_continue", json!({"agentId":agent_id,"id":id,"goal":goal})).await
    }
    /// Answer one live engine approval request.
    pub async fn approve(agent_id: String, id: String, accept: bool) -> Result<(), String> {
        call(
            "approval",
            json!({"agentId":agent_id,"id":id,"decision":if accept{"accept"}else{"decline"}}),
        )
        .await
    }
    /// Remove an explicitly saved preference.
    pub async fn remove_memory(agent_id: String, id: String) -> Result<(), String> {
        call("memory_delete", json!({"agentId":agent_id,"id":id})).await
    }
    /// Choose a project folder without changing it until settings are saved.
    pub async fn choose_workspace() -> Result<String, String> {
        let paths =
            pick_paths(nsh_core::file_dialog::OpenDialog::folders().button_label("选择项目"))
                .await?;
        Ok(paths
            .and_then(|p| p.first().cloned())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default())
    }
    /// Copy selected files into the private attachment store for an executor to read.
    pub async fn attach_files() -> Result<String, String> {
        let paths = pick_paths(
            nsh_core::file_dialog::OpenDialog::files()
                .multiple(true)
                .button_label("添加文件"),
        )
        .await?
        .unwrap_or_default();
        blocking(move || {
            if paths.is_empty() {
                return Ok(String::new());
            }
            if paths.len() > 10 {
                return Err("一次最多添加 10 个文件".into());
            }
            for path in &paths {
                let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
                if !meta.is_file() || meta.len() > 20 * 1024 * 1024 {
                    return Err("请选择不超过 20 MB 的普通文件".into());
                }
            }
            let dir = personal::data_dir()
                .join("attachments")
                .join(uuid::Uuid::new_v4().to_string());
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let mut lines = vec!["请让执行助手读取这些附件：".to_string()];
            for (index, path) in paths.iter().enumerate() {
                let name = path.file_name().ok_or("文件没有名称")?.to_string_lossy();
                let dest = dir.join(format!("{index}-{name}"));
                std::fs::copy(path, &dest).map_err(|e| e.to_string())?;
                lines.push(format!("- `{}`", dest.display()));
            }
            Ok(lines.join("\n"))
        })
        .await
        .map_err(|e| e.to_string())?
    }
    /// Restore a draft from the private data directory.
    pub fn draft(key: String) -> String {
        std::fs::read_to_string(personal::data_dir().join(format!("draft-{}.txt", safe_key(&key))))
            .unwrap_or_default()
    }
    /// Persist a draft without submitting it.
    pub fn save_draft(key: String, text: String) -> Result<(), String> {
        std::fs::write(
            personal::data_dir().join(format!("draft-{}.txt", safe_key(&key))),
            text,
        )
        .map_err(|e| e.to_string())
    }
}
fn safe_key(key: &str) -> String {
    key.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(64)
        .collect()
}
#[native_module("personal/native")]
fn native(registry: &mut Registry) {
    registry.module::<Personal>();
}
