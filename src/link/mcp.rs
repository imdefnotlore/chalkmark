use crate::claude::desk::Outcome;
use crate::claude::tools::{DESKTOP, TEACHER, desktop_tools};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use rmcp::model::*;
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

const CLOSED: &str = "The board isn't open. Call open_board first.";

struct Board;

async fn open() -> Result<Outcome, String> {
    let ready = || Ok(Outcome { text: "The board is open.".into(), picture: None });
    if super::call(super::FOCUS, Value::Null).await.is_some() {
        return ready();
    }
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut command = std::process::Command::new(program);
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    command.spawn().map_err(|error| format!("Chalkmark couldn't start: {error}"))?;
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        if super::call(super::FOCUS, Value::Null).await.is_some() {
            return ready();
        }
    }
    Err("Chalkmark was started but didn't answer. Ask the student to open it.".into())
}

impl ServerHandler for Board {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions(format!("{TEACHER}\n\n{DESKTOP}"))
            .with_server_info(Implementation::new("chalkmark", env!("CARGO_PKG_VERSION")))
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let tools = desktop_tools().into_iter().map(|tool| {
            let schema = tool.schema.as_object().cloned().unwrap_or_default();
            Tool::new(tool.name, tool.description, Arc::new(schema))
                .with_annotations(ToolAnnotations::new().read_only(tool.read_only).destructive(false).open_world(false))
        });
        Ok(ListToolsResult::with_all_items(tools.collect()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let input = request.arguments.map_or(json!({}), Value::Object);
        let result = match request.name.as_ref() {
            "open_board" => open().await,
            name => super::call(name, input).await.unwrap_or_else(|| Err(CLOSED.into())),
        };
        let result = match result {
            Ok(Outcome { text, picture }) => {
                let picture = picture.map(|bytes| {
                    let kind = crate::picture::mime(&bytes);
                    ContentBlock::image(BASE64_STANDARD.encode(bytes), kind)
                });
                CallToolResult::success(picture.into_iter().chain([ContentBlock::text(text)]).collect())
            }
            Err(text) => CallToolResult::error(vec![ContentBlock::text(text)]),
        };
        Ok(result.into())
    }
}

pub async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    Board.serve(rmcp::transport::stdio()).await?.waiting().await?;
    Ok(())
}
