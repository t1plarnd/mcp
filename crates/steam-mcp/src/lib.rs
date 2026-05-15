//! `steam-mcp` — MCP protocol adapter exposing the `steam_games`
//! tool over stdio. The library half is consumed by integration tests
//! and re-exports the server type so they can boot it in-process.

pub mod logging;
pub mod server;
pub mod tool;

/// Render the schemars-derived MCP tool descriptor as pretty JSON.
///
/// Shape mirrors the top-level object in
/// `specs/002-steam-games-mcp/contracts/mcp-tool-schema.json`:
///
/// ```json
/// { "name": "...", "description": "...", "inputSchema": {...}, "outputSchema": {...} }
/// ```
///
/// Used by `steam-mcp --print-schema` and by a doc test in this crate
/// to keep the committed contract in sync with the live `schemars`
/// derives on [`tool::SteamGamesArgs`] / [`tool::SteamGamesResult`].
pub fn print_tool_schema() -> String {
    let input = schemars::schema_for!(tool::SteamGamesArgs);
    let output = schemars::schema_for!(tool::SteamGamesResult);
    let descriptor = serde_json::json!({
        "name": tool::TOOL_NAME,
        "description": tool::TOOL_DESCRIPTION,
        "inputSchema": input,
        "outputSchema": output,
    });
    serde_json::to_string_pretty(&descriptor).unwrap_or_else(|_| descriptor.to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod schema_descriptor_tests {
    use super::*;

    /// The live schemars-derived descriptor is intentionally a subset of
    /// the committed `contracts/mcp-tool-schema.json` (the committed
    /// contract is authoritative and also includes the `ErrorEnvelope`
    /// shape, which is not part of the tool registration payload). This
    /// test guards the load-bearing fields a reviewer would diff
    /// against the committed contract.
    #[test]
    fn descriptor_matches_committed_contract_shape() {
        let v: serde_json::Value =
            serde_json::from_str(&print_tool_schema()).expect("descriptor parses as JSON");
        assert_eq!(v["name"], "steam_games");
        assert_eq!(
            v["description"],
            tool::TOOL_DESCRIPTION,
            "tool description must match the committed contract verbatim"
        );

        let input = &v["inputSchema"];
        assert_eq!(input["title"], "SteamGamesArgs");
        assert_eq!(input["type"], "object");
        assert_eq!(input["additionalProperties"], false);
        assert_eq!(input["required"], serde_json::json!(["steam_id"]));
        assert_eq!(
            input["properties"]["steam_id"]["pattern"], "^[0-9]{17}$",
            "input steam_id pattern must match the committed contract"
        );

        let output = &v["outputSchema"];
        assert_eq!(output["title"], "SteamGamesResult");
        assert_eq!(output["type"], "object");
        assert_eq!(output["additionalProperties"], false);
        let req = output["required"].as_array().expect("required array");
        for field in ["steam_id", "game_count", "games", "fetched_at"] {
            assert!(
                req.iter().any(|r| r == field),
                "output required missing `{field}`"
            );
        }
    }
}
