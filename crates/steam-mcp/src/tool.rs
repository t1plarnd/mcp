//! `steam_games` MCP tool — input / output structs (`schemars`-annotated
//! so the JSON Schema travels with the type), the error envelope
//! serializer, and the handler that bridges the MCP request to
//! `steam-core::SteamClient`.

use chrono::{DateTime, Utc};
use rmcp::model::{CallToolResult, Content};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use steam_core::{
    ApiCredential, ErrorCategory, OwnedGame, OwnedGames, SteamClient, SteamError, SteamId,
    DEFAULT_BASE_URL,
};

use crate::logging::instrument_call;

/// Canonical tool name. MUST match `contracts/mcp-tool-schema.json`.
pub const TOOL_NAME: &str = "steam_games";

/// Canonical tool description. MUST match `contracts/mcp-tool-schema.json`.
pub const TOOL_DESCRIPTION: &str = "Retrieve the list of games owned by a Steam user, sourced live from the Steam Web API. Returns app id, title, total playtime, and (when available) last-played timestamp and icon URL.";

const STEAM_API_KEY_ENV: &str = "STEAM_API_KEY";
const STEAM_API_BASE_URL_ENV: &str = "STEAM_API_BASE_URL";

/// Tool input arguments. `#[serde(deny_unknown_fields)]` is what
/// makes `schemars` emit `additionalProperties: false` and what makes
/// rmcp's `Parameters<_>` extractor reject unknown args at parse time.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SteamGamesArgs {
    /// 17-digit Steam community ID (SteamID64).
    #[schemars(regex(pattern = r"^[0-9]{17}$"))]
    pub steam_id: String,

    /// Result formatting hint. `json` returns the structured object;
    /// `summary` additionally includes a human-readable line.
    #[serde(default)]
    pub format: Option<Format>,
}

/// Tool output formatting hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Json,
    Summary,
}

/// Tool success payload. Mirrors `SteamGamesResult` in
/// `contracts/mcp-tool-schema.json` byte-for-byte.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SteamGamesResult {
    pub steam_id: String,
    pub game_count: u32,
    pub games: Vec<OwnedGameOut>,
    pub fetched_at: DateTime<Utc>,
}

/// Public, schema-stable game shape. Diverges from the wire-side
/// `steam_core::OwnedGame` only in field names already aligned to the
/// MCP contract — kept here so the contract is locked at the MCP
/// boundary and not at the `steam-core` boundary.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OwnedGameOut {
    pub app_id: u32,
    pub name: String,
    pub playtime_minutes: u32,
    pub last_played_at: Option<DateTime<Utc>>,
    pub icon_url: Option<String>,
}

impl From<OwnedGame> for OwnedGameOut {
    fn from(g: OwnedGame) -> Self {
        OwnedGameOut {
            app_id: g.app_id,
            name: g.name,
            playtime_minutes: g.playtime_minutes,
            last_played_at: g.last_played_at,
            icon_url: g.icon_url,
        }
    }
}

impl From<OwnedGames> for SteamGamesResult {
    fn from(o: OwnedGames) -> Self {
        SteamGamesResult {
            steam_id: o.steam_id.to_string(),
            game_count: o.game_count,
            games: o.games.into_iter().map(OwnedGameOut::from).collect(),
            fetched_at: o.fetched_at,
        }
    }
}

/// Build the MCP error envelope payload (the JSON object returned as
/// the text content of an error result). Variant names match the
/// `ErrorEnvelope.category` enum in
/// `contracts/mcp-tool-schema.json` byte-for-byte.
pub fn error_envelope(category: ErrorCategory, message: &str) -> serde_json::Value {
    serde_json::json!({
        "error": {
            "category": category.as_str(),
            "message": message,
        }
    })
}

/// Tool handler. Accepts the raw JSON arguments object, performs
/// JSON-Schema-equivalent validation (deny_unknown_fields,
/// SteamID64 pattern) at the MCP boundary so a `SchemaValidation`
/// failure never reaches `steam-core` (FR-006), then drives
/// `steam-core` and maps every outcome into a `CallToolResult` plus the
/// outcome label used by the tracing event.
pub async fn handle(raw: serde_json::Value) -> CallToolResult {
    // Use the input value for the tracing field even if validation
    // ultimately rejects it. Falls back to "<missing>" when the
    // `steam_id` key is absent or not a string.
    let steam_id_for_log = raw
        .get("steam_id")
        .and_then(|v| v.as_str())
        .unwrap_or("<missing>")
        .to_string();

    instrument_call(steam_id_for_log, move || async move {
        let args = match validate_args(raw) {
            Ok(a) => a,
            Err(()) => {
                return (
                    envelope_result(ErrorCategory::SchemaValidation),
                    ErrorCategory::SchemaValidation.as_str(),
                );
            }
        };
        match run(&args).await {
            Ok(result) => success_result(&result),
            Err(category) => (envelope_result(category), category.as_str()),
        }
    })
    .await
}

/// JSON-schema-equivalent validation gate for the tool input. Returns
/// `Err(())` for any deviation from the declared schema: unknown
/// fields, missing required fields, wrong types, or a `steam_id` that
/// does not match `^[0-9]{17}$`. Caller maps this to a
/// `SchemaValidation` envelope and MUST NOT proceed to `steam-core`.
fn validate_args(raw: serde_json::Value) -> Result<SteamGamesArgs, ()> {
    let args: SteamGamesArgs = serde_json::from_value(raw).map_err(|_| ())?;
    if args.steam_id.len() != 17 || !args.steam_id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(());
    }
    Ok(args)
}

async fn run(args: &SteamGamesArgs) -> Result<SteamGamesResult, ErrorCategory> {
    let steam_id = SteamId::parse(&args.steam_id)?;
    let credential = ApiCredential::from_env(STEAM_API_KEY_ENV)?;
    let base_url =
        std::env::var(STEAM_API_BASE_URL_ENV).unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());
    let client = SteamClient::with_base_url(base_url).map_err(|e: SteamError| e.category)?;
    let owned = client
        .get_owned_games(&credential, &steam_id)
        .await
        .map_err(|e: SteamError| e.category)?;
    Ok(SteamGamesResult::from(owned))
}

fn success_result(result: &SteamGamesResult) -> (CallToolResult, &'static str) {
    let content = match Content::json(result) {
        Ok(c) => c,
        Err(_) => {
            return (
                envelope_result(ErrorCategory::MalformedUpstream),
                "MalformedUpstream",
            )
        }
    };
    (CallToolResult::success(vec![content]), "ok")
}

fn envelope_result(category: ErrorCategory) -> CallToolResult {
    let envelope = error_envelope(category, category.message());
    let text = serde_json::to_string(&envelope).unwrap_or_else(|_| {
        format!(
            "{{\"error\":{{\"category\":\"{}\",\"message\":\"{}\"}}}}",
            category.as_str(),
            category.message()
        )
    });
    CallToolResult::error(vec![Content::text(text)])
}
