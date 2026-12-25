pub mod desktop;
pub mod mcp;
pub mod server;

use crate::claude::desk::Outcome;
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::timeout;

pub const WAIT: Duration = Duration::from_secs(45);
pub const FOCUS: &str = "focus";
pub const NEXT: &str = "next_request";

#[derive(Serialize, Deserialize)]
struct Door {
    port: u16,
    token: String,
}

#[derive(Serialize, Deserialize)]
struct Call {
    token: String,
    tool: String,
    input: Value,
}

#[derive(Serialize, Deserialize)]
struct Answer {
    text: String,
    #[serde(default)]
    picture: Option<String>,
    failed: bool,
}

fn door_path() -> PathBuf {
    crate::files::home().join("link.json")
}

pub async fn call(tool: &str, input: Value) -> Option<Result<Outcome, String>> {
    let door: Door = serde_json::from_slice(&std::fs::read(door_path()).ok()?).ok()?;
    let socket = timeout(Duration::from_secs(1), TcpStream::connect(("127.0.0.1", door.port))).await.ok()?.ok()?;
    let mut socket = BufReader::new(socket);
    let mut line = serde_json::to_vec(&Call { token: door.token, tool: tool.to_owned(), input }).ok()?;
    line.push(b'\n');
    socket.get_mut().write_all(&line).await.ok()?;
    let limit = if tool == FOCUS { Duration::from_secs(2) } else { WAIT + Duration::from_secs(10) };
    let mut raw = String::new();
    timeout(limit, socket.read_line(&mut raw)).await.ok()?.ok()?;
    let answer: Answer = serde_json::from_str(&raw).ok()?;
    if answer.failed {
        return Some(Err(answer.text));
    }
    let picture = answer.picture.and_then(|data| BASE64_STANDARD.decode(data).ok());
    Some(Ok(Outcome { text: answer.text, picture }))
}
