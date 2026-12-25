use super::desk::Outcome;
use super::tools::{TEACHER, board_tools};
use anthropic::Client;
use anthropic::error::{ApiErrorKind, CallError, StreamError};
use anthropic::types::beta::messages::*;
use anthropic::types::messages::Model;
use serde_json::Value;
use tokio::sync::oneshot;

const MAX_TURNS: usize = 24;

pub enum Event {
    Words(String),
    Tool { name: String, input: Value, reply: oneshot::Sender<Result<Outcome, String>> },
}

pub struct Talk {
    pub model: String,
    pub level: String,
    pub history: Vec<BetaMessageParam>,
    pub content: Vec<BetaContentBlockParam>,
    pub stop_after: Option<&'static str>,
}

fn explain(kind: ApiErrorKind, message: Option<&str>) -> String {
    match kind {
        ApiErrorKind::Authentication => "That API key was turned down. Check it under Claude.",
        ApiErrorKind::PermissionDenied | ApiErrorKind::NotFound => {
            "Your API key can't use this model. Pick another one under Claude."
        }
        ApiErrorKind::RateLimit => "Too many requests for your API key right now. Wait a minute, then try again.",
        ApiErrorKind::ContentTooLarge => "That file is too big to send. Try fewer pages.",
        _ if message.is_some_and(|m| m.to_lowercase().contains("credit balance")) => {
            "Your API account is out of credit. Add some in the Claude Console."
        }
        ApiErrorKind::BadRequest => {
            return format!("Claude couldn't take that: {}", message.unwrap_or("the request was refused"));
        }
        _ => "Claude is busy right now. Try again in a moment.",
    }
    .into()
}

const OFFLINE: &str = "Couldn't reach Claude. Check your internet connection and try again.";

fn call_error(error: CallError) -> String {
    match &error {
        CallError::Api(api) => explain(api.kind(), api.message()),
        CallError::Timeout(_) | CallError::Connection(_) => OFFLINE.into(),
        _ => format!("Something went wrong: {error}"),
    }
}

fn stream_error(error: StreamError) -> String {
    match &error {
        StreamError::Event(event) => explain(event.kind(), event.message()),
        StreamError::Timeout(_) | StreamError::Connection(_) => OFFLINE.into(),
        _ => format!("Something went wrong: {error}"),
    }
}

fn result_block(call: &BetaToolUseBlock, result: Result<Outcome, String>) -> BetaToolResultBlockParam {
    match result {
        Ok(Outcome { text, picture: Some(bytes) }) => {
            let picture: BetaToolResultBlockParamContentItem = image_block(bytes).into();
            call.result(vec![picture, text.into()])
        }
        Ok(Outcome { text, picture: None }) => call.result(text),
        Err(error) => call.error_result(error),
    }
}

pub fn image_block(bytes: Vec<u8>) -> BetaImageBlockParam {
    let kind = match crate::picture::mime(&bytes) {
        "image/jpeg" => BetaBase64ImageSourceMediaType::Jpeg,
        _ => BetaBase64ImageSourceMediaType::Png,
    };
    BetaImageBlockParam::from_bytes(bytes, kind)
}

pub fn pdf_block(bytes: Vec<u8>) -> BetaRequestDocumentBlock {
    BetaRequestDocumentBlock::from_pdf_bytes(bytes)
}

fn request(talk: &Talk) -> Result<MessageCreateParams, String> {
    let level = if talk.level.trim().is_empty() {
        String::new()
    } else {
        format!("\n\nThe student's level: {}", talk.level.trim())
    };
    let mut params = MessageCreateParams::new(Model::from(talk.model.as_str()), talk.history.clone(), 32000)
        .system(MessageCreateSystem::Text(format!("{TEACHER}{level}")))
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium))
        .cache_control(BetaCacheControl::Ephemeral(BetaCacheControlEphemeral::new()));
    for tool in board_tools() {
        let schema = BetaToolInputSchema::try_from(tool.schema).map_err(|error| error.to_string())?;
        params = params.add_tool(BetaTool::new(tool.name, schema).description(tool.description));
    }
    if !talk.model.contains("haiku") {
        params = params.add_beta("server-side-fallback-2026-07-01").fallbacks(BetaFallbacksParam::Default);
    }
    Ok(params)
}

pub async fn with_key(key: String, talk: Talk, send: impl Fn(Event)) -> Result<Vec<BetaMessageParam>, String> {
    let client = Client::new(key).map_err(|_| "That API key doesn't look right.".to_owned())?;
    run(&client, talk, send).await
}

async fn run(client: &Client, mut talk: Talk, send: impl Fn(Event)) -> Result<Vec<BetaMessageParam>, String> {
    talk.history.push(BetaMessageParam::user(std::mem::take(&mut talk.content)));
    let mut params = request(&talk)?;
    let mut keep = |params: MessageCreateParams, message: BetaMessageParam| {
        talk.history.push(message.clone());
        params.add_message(message)
    };
    for _ in 0..MAX_TURNS {
        let mut stream = client.beta().messages().create_stream(&params).accumulate().await.map_err(call_error)?;
        let mut spoke = false;
        while let Some(event) = stream.try_next().await.map_err(stream_error)? {
            if let Some(words) = event.text_delta() {
                spoke = true;
                send(Event::Words(words.to_owned()));
            }
        }
        let mut message = stream.final_message().await.map_err(stream_error)?;
        message.content.retain(|block| !matches!(block, BetaContentBlock::Text(text) if text.text.is_empty()));
        match &message.stop_reason {
            Some(BetaStopReason::ToolUse) => {}
            Some(BetaStopReason::PauseTurn) => {
                params = keep(params, message.into());
                continue;
            }
            Some(BetaStopReason::EndTurn) => {
                keep(params, message.into());
                return Ok(talk.history);
            }
            Some(BetaStopReason::Refusal) => return Err("Claude can't help with that one.".into()),
            Some(BetaStopReason::ModelContextWindowExceeded) => {
                return Err("This chat has got too long. Start a new one.".into());
            }
            _ => return Err("The answer was cut short. Try again.".into()),
        }
        if spoke {
            send(Event::Words("\n".into()));
        }
        let mut results = Vec::new();
        let mut finished = false;
        for call in message.tool_uses() {
            let (reply, answer) = oneshot::channel();
            let input =
                call.parse_input::<Value>().map_err(|_| "The answer came back garbled. Try again.".to_owned())?;
            send(Event::Tool { name: call.name.clone(), input, reply });
            let result = answer.await.unwrap_or_else(|_| Err("The board was closed.".into()));
            finished |= result.is_ok() && talk.stop_after == Some(call.name.as_str());
            results.push(result_block(call, result));
        }
        params = keep(params, message.into());
        params = keep(params, BetaMessageParam::user(results));
        if finished {
            return Ok(talk.history);
        }
    }
    Err("That took too many steps, so it was stopped.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Mutex;
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    fn events(blocks: &[Value], stop: &str) -> String {
        let message = json!({
            "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-opus-5-6", "content": [],
            "stop_reason": null, "stop_sequence": null, "usage": { "input_tokens": 1, "output_tokens": 1 },
        });
        let mut out = vec![json!({ "type": "message_start", "message": message })];
        for (index, block) in blocks.iter().enumerate() {
            let mut start = block.clone();
            let delta = if block["type"] == "text" {
                start["text"] = json!("");
                json!({ "type": "text_delta", "text": block["text"] })
            } else {
                start["input"] = json!({});
                json!({ "type": "input_json_delta", "partial_json": block["input"].to_string() })
            };
            out.push(json!({ "type": "content_block_start", "index": index, "content_block": start }));
            out.push(json!({ "type": "content_block_delta", "index": index, "delta": delta }));
            out.push(json!({ "type": "content_block_stop", "index": index }));
        }
        let delta = json!({ "stop_reason": stop, "stop_sequence": null });
        out.push(json!({ "type": "message_delta", "delta": delta, "usage": { "output_tokens": 1 } }));
        out.push(json!({ "type": "message_stop" }));
        let line = |event: Value| format!("event: {}\ndata: {event}\n\n", event["type"].as_str().unwrap());
        out.into_iter().map(line).collect()
    }

    async fn pretend(
        answers: Vec<(&'static str, &'static str, String)>,
    ) -> (Client, tokio::task::JoinHandle<Vec<Value>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let mut seen = Vec::new();
            for (status, kind, body) in answers {
                let (socket, _) = listener.accept().await.unwrap();
                let mut socket = BufReader::new(socket);
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    socket.read_line(&mut line).await.unwrap();
                    if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                }
                let mut raw = vec![0; length];
                socket.read_exact(&mut raw).await.unwrap();
                seen.push(serde_json::from_slice(&raw).unwrap());
                let head = format!(
                    "HTTP/1.1 {status}\r\ncontent-type: {kind}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                socket.get_mut().write_all((head + &body).as_bytes()).await.unwrap();
            }
            seen
        });
        let client = Client::builder().api_key("test").base_url(address).max_retries(0).build().unwrap();
        (client, server)
    }

    fn talk(stop_after: Option<&'static str>) -> Talk {
        Talk {
            model: "claude-opus-5-6".into(),
            level: "Class 11".into(),
            history: Vec::new(),
            content: vec!["Give me a question".into()],
            stop_after,
        }
    }

    const STREAM: &str = "text/event-stream";

    #[tokio::test]
    async fn runs_tools_until_claude_is_done() {
        let input = json!({ "questions": ["1 + 1"] });
        let call = json!({ "type": "tool_use", "id": "toolu_1", "name": "add_questions", "input": input });
        let first = events(&[json!({ "type": "text", "text": "Sure." }), call], "tool_use");
        let second = events(&[json!({ "type": "text", "text": "Done." })], "end_turn");
        let (client, server) = pretend(vec![("200 OK", STREAM, first), ("200 OK", STREAM, second)]).await;
        let words = Mutex::new(String::new());
        let send = |event| match event {
            Event::Words(more) => words.lock().unwrap().push_str(&more),
            Event::Tool { name, input: got, reply } => {
                assert_eq!((name.as_str(), &got), ("add_questions", &input));
                let _ = reply.send(Ok(Outcome { text: "Added 1.".into(), picture: None }));
            }
        };
        let history = run(&client, talk(None), send).await.unwrap();
        assert_eq!(history.len(), 4);
        assert_eq!(*words.lock().unwrap(), "Sure.\nDone.");
        let seen = server.await.unwrap();
        assert_eq!(seen[0]["tools"].as_array().unwrap().len(), 5);
        assert!(seen[0]["system"].as_str().unwrap().ends_with("Class 11"));
        let result = &seen[1]["messages"][2]["content"][0];
        assert_eq!((result["type"].as_str(), result["tool_use_id"].as_str()), (Some("tool_result"), Some("toolu_1")));
    }

    #[tokio::test]
    async fn explains_what_went_wrong() {
        let body =
            json!({ "type": "error", "error": { "type": "authentication_error", "message": "invalid x-api-key" } });
        let refused = events(&[], "refusal");
        let answers = vec![("401 Unauthorized", "application/json", body.to_string()), ("200 OK", STREAM, refused)];
        let (client, _server) = pretend(answers).await;
        let error = run(&client, talk(None), |_| ()).await.unwrap_err();
        assert!(error.contains("key was turned down"), "{error}");
        let error = run(&client, talk(None), |_| ()).await.unwrap_err();
        assert!(error.contains("can't help"), "{error}");
    }
}
