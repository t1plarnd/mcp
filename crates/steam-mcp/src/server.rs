//! MCP server: registers the single `steam_games` tool via the rmcp
//! `tool_router` derive macro, advertises tool capability in
//! `get_info`, and delegates all argument validation +
//! `steam-core` dispatch to `crate::tool::handle`.

use std::future::Future;

use rmcp::{
    handler::server::{router::tool::ToolRouter, tool::Parameters},
    model::{CallToolResult, Implementation, ProtocolVersion, ServerCapabilities, ServerInfo},
    tool, tool_handler, tool_router, ServerHandler,
};

use crate::tool::{handle, SteamGamesArgs};

#[derive(Clone)]
pub struct SteamMcpServer {
    tool_router: ToolRouter<Self>,
}

impl Default for SteamMcpServer {
    fn default() -> Self {
        Self::new()
    }
}

#[tool_router]
impl SteamMcpServer {
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    // Tool input is extracted as a raw `serde_json::Value` so the
    // handler can validate it against the declared schema itself and
    // return a `SchemaValidation` envelope (FR-006) for any deviation.
    // The schema advertised on `tools/list` is still the schemars-
    // derived schema for `SteamGamesArgs` — overridden explicitly via
    // `input_schema` so it does not collapse to "any object".
    #[tool(
        name = "steam_games",
        description = "Retrieve the list of games owned by a Steam user, sourced live from the Steam Web API. Returns app id, title, total playtime, and (when available) last-played timestamp and icon URL.",
        input_schema = rmcp::handler::server::tool::cached_schema_for_type::<SteamGamesArgs>()
    )]
    async fn steam_games(
        &self,
        Parameters(args): Parameters<serde_json::Value>,
    ) -> Result<CallToolResult, rmcp::Error> {
        Ok(handle(args).await)
    }
}

#[tool_handler]
impl ServerHandler for SteamMcpServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::default(),
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            server_info: Implementation {
                name: "steam-mcp".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
            instructions: Some(
                "Exposes a `steam_games` tool that fetches a Steam library via the Steam Web API."
                    .to_string(),
            ),
        }
    }
}
