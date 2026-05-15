//! `steam-mcp` — MCP protocol adapter entry point.
//!
//! Boots the `rmcp` stdio server with the single `steam_games` tool.
//! `stdout` is owned by the rmcp transport; all logs go to stderr.
//!
//! Debug subcommand: `steam-mcp --print-schema` writes the
//! schemars-derived tool descriptor (`{name, description, inputSchema,
//! outputSchema}`) to stdout and exits without booting the transport.
//! Used to diff against `specs/002-steam-games-mcp/contracts/mcp-tool-schema.json`.

use rmcp::{transport::io::stdio, ServiceExt};

use steam_mcp::{logging, print_tool_schema, server::SteamMcpServer};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|a| a == "--print-schema") {
        println!("{}", print_tool_schema());
        return Ok(());
    }

    logging::init();
    tracing::info!("steam-mcp starting on stdio transport");

    let transport = stdio();
    let server = SteamMcpServer::new();
    let service = server.serve(transport).await?;
    service.waiting().await?;
    Ok(())
}
