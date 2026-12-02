#[cfg(feature = "native")]
use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    path::PathBuf,
    time::Duration,
};

#[derive(Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "native", derive(JsObject))]
pub struct Message {
    #[serde(default)]
    pub related_agent_id: String,
    #[serde(default)]
    pub related_task_id: String,
    pub id: String,
    pub role: String,
    pub text: String,
    pub reply_to: String,
    pub status: String,
    pub at: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "native", derive(JsObject))]
pub struct Task {
    pub requester_id: String,
    pub assignee_id: String,
    pub parent_id: String,
    pub id: String,
    pub title: String,
    pub goal: String,
    pub cwd: String,
    pub status: String,
    pub session: String,
    pub turn: String,
    pub revision: u32,
    pub result: String,
    pub trace: String,
    pub review: String,
    pub error: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "native", derive(JsObject))]
pub struct Approval {
    pub id: String,
    pub task_id: String,
    pub method: String,
    pub detail: String,
    pub status: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "native", derive(JsObject))]
pub struct Memory {
    pub id: String,
    pub text: String,
    pub source: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "native", derive(JsObject))]
pub struct Settings {
    pub kernel: String,
    pub duty: String,
    pub name: String,
    pub workspace: String,
    pub pi_path: String,
    pub codex_path: String,
    pub provider: String,
    pub model: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "native", derive(JsObject))]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub duty: String,
    pub kernel: String,
    pub status: String,
    pub activity: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "native", derive(JsObject))]
pub struct Snapshot {
    pub agents: Vec<Agent>,
    pub main_agent_id: String,
    pub selected_agent_id: String,
    pub sequence: u32,
    pub main_status: String,
    pub activity: String,
    pub error: String,
    pub pi_session: String,
    pub messages: Vec<Message>,
    pub tasks: Vec<Task>,
    pub approvals: Vec<Approval>,
    pub memories: Vec<Memory>,
    pub settings: Settings,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Endpoint {
    pub address: String,
    pub token: String,
}
pub fn data_dir() -> PathBuf {
    std::env::var_os("PERSONAL_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                .join("Library/Application Support/PersonalNSH")
        })
}
pub fn request(method: &str, args: serde_json::Value) -> Result<serde_json::Value, String> {
    let endpoint: Endpoint = serde_json::from_slice(
        &fs::read(data_dir().join("endpoint.json"))
            .map_err(|_| "后台尚未启动，请使用 scripts/personal run".to_string())?,
    )
    .map_err(|e| e.to_string())?;
    call(&endpoint, method, args)
}
pub fn call(
    endpoint: &Endpoint,
    method: &str,
    args: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let mut socket = TcpStream::connect_timeout(
        &endpoint.address.parse().map_err(|_| "无效的后台地址")?,
        Duration::from_secs(2),
    )
    .map_err(|e| e.to_string())?;
    socket
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;
    let body = serde_json::to_string(&serde_json::json!({"method":method,"args":args}))
        .map_err(|e| e.to_string())?;
    write!(socket,"POST /rpc HTTP/1.0\r\nHost: {}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",endpoint.address,endpoint.token,body.len(),body).map_err(|e| e.to_string())?;
    let mut response = String::new();
    socket
        .read_to_string(&mut response)
        .map_err(|e| e.to_string())?;
    let (_, json) = response.split_once("\r\n\r\n").ok_or("无效的后台响应")?;
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if let Some(error) = value.get("error") {
        return Err(error.as_str().unwrap_or("后台请求失败").to_string());
    }
    Ok(value["result"].clone())
}
