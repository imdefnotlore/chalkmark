use super::{Answer, Call, Door, NEXT, WAIT, door_path};
use crate::claude::desk::Outcome;
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde_json::Value;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::time::timeout;

const LONGEST: u64 = 4 * 1024 * 1024;

pub struct Request {
    pub tool: String,
    pub input: Value,
    pub reply: oneshot::Sender<Result<Outcome, String>>,
}

fn new_token() -> std::io::Result<String> {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).map_err(|error| std::io::Error::other(error.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub async fn listen(send: impl Fn(Request) + Send + Sync + 'static) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let door = Door { port: listener.local_addr()?.port(), token: new_token()? };
    crate::files::write(&door_path(), &serde_json::to_vec(&door)?)?;
    let send = Arc::new(send);
    let token: Arc<str> = door.token.into();
    loop {
        let (socket, _) = listener.accept().await?;
        let (send, token) = (send.clone(), token.clone());
        tokio::spawn(async move { serve(socket, &token, &*send).await });
    }
}

async fn serve(socket: TcpStream, token: &str, send: &(impl Fn(Request) + Sync)) -> Option<()> {
    let (from, mut to) = socket.into_split();
    let mut line = String::new();
    BufReader::new(from.take(LONGEST)).read_line(&mut line).await.ok()?;
    let call: Call = serde_json::from_str(&line).ok()?;
    if call.token != token {
        return None;
    }
    let waiting = call.tool == NEXT;
    let (reply, answer) = oneshot::channel();
    send(Request { tool: call.tool, input: call.input, reply });
    let result = match timeout(WAIT, answer).await {
        Ok(Ok(result)) => result,
        Err(_) if waiting => {
            Ok(Outcome { text: "Nothing yet. Call next_request again to keep watching.".into(), picture: None })
        }
        _ => Err("The board didn't answer. Try again.".into()),
    };
    let answer = match result {
        Ok(Outcome { text, picture }) => {
            Answer { text, picture: picture.map(|bytes| BASE64_STANDARD.encode(bytes)), failed: false }
        }
        Err(text) => Answer { text, picture: None, failed: true },
    };
    let mut raw = serde_json::to_vec(&answer).ok()?;
    raw.push(b'\n');
    to.write_all(&raw).await.ok()
}
