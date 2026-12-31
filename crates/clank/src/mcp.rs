use crate::config::Key;
use crate::sent::{self, Kind, Parcel, To};
use crate::{Plain, web};
use anyhow::Result;
use rmcp::model::{CallToolRequestParams, CallToolResult, Tool};
use rmcp::service::{Peer, RoleClient, ServiceError, ServiceExt};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use serde_json::{Map, Value};
use std::time::Duration;

const LARGEST_ANSWER: usize = 1_000_000;
const LONGEST_WORDS: usize = 4000;

pub trait Line: Send + Sync {
    fn offers(&self) -> Result<Vec<Tool>>;
    fn call(&self, tool: &str, with: Map<String, Value>) -> Result<String>;
}

pub struct Server {
    pub to: To,
    pub url: String,
    pub key: Option<Key>,
    pub patience: Duration,
}

fn words(answer: &CallToolResult) -> String {
    let texts: Vec<_> =
        answer.content.iter().filter_map(|part| part.as_text()).map(|part| part.text.as_str()).collect();
    let said = match &answer.structured_content {
        Some(facts) if texts.is_empty() => facts.to_string(),
        _ => texts.join(" "),
    };
    said.chars().take(LONGEST_WORDS).collect()
}

impl Server {
    fn visit<T>(&self, parcel: Parcel, task: impl AsyncFnOnce(&Peer<RoleClient>) -> Result<T>) -> Result<T> {
        if !web::keeps_a_key_safe(&self.url) {
            return Err(Plain::error("But that address isn't a safe one."));
        }
        sent::note(parcel, &self.url);
        let config = StreamableHttpClientTransportConfig::with_uri(self.url.as_str())
            .max_json_response_size(LARGEST_ANSWER)
            .max_sse_event_size(LARGEST_ANSWER);
        let config = match &self.key {
            Some(key) => config.auth_header(key.reveal()),
            None => config,
        };
        let talk = async {
            let client = ().serve(StreamableHttpClientTransport::from_config(config)).await?;
            let done = task(client.peer()).await;
            client.cancel().await?;
            done
        };
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        runtime.block_on(async { tokio::time::timeout(self.patience, talk).await })?
    }
}

impl Line for Server {
    fn offers(&self) -> Result<Vec<Tool>> {
        self.visit(Kind::Hello.to(self.to), async |server| Ok(server.list_all_tools().await?))
    }

    fn call(&self, tool: &str, with: Map<String, Value>) -> Result<String> {
        let asked = CallToolRequestParams::new(tool.to_owned()).with_arguments(with);
        let kind = if self.to == To::OtherRobot { Kind::Chat } else { Kind::Request };
        let answer = self.visit(kind.to(self.to), async |server| match server.call_tool(asked).await {
            Err(ServiceError::McpError(problem)) => Err(Plain::refusal(format!("it refused: {problem}"))),
            answer => Ok(answer?),
        })?;
        if answer.is_error == Some(true) {
            Err(Plain::refusal(format!("it refused: {}", words(&answer))))
        } else {
            Ok(words(&answer))
        }
    }
}
