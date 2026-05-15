//! Structured-logging bootstrap and the `instrument_call` helper that
//! wraps every `steam_games` invocation in a single closing tracing
//! event carrying `request_id`, `tool_name`, `steam_id`, `outcome`,
//! `duration_ms`, and `started_at`. The helper guarantees the event
//! fires on every code path including errors.

use std::future::Future;
use std::time::Instant;

use chrono::Utc;
use rmcp::model::CallToolResult;
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

use crate::tool::TOOL_NAME;

/// Install the production tracing subscriber. Writes to **stderr only**
/// — `stdout` is owned by the MCP stdio transport. Safe to call
/// multiple times; the second and subsequent calls become a no-op.
pub fn init() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

/// Wrap a tool-handler future in tracing instrumentation. The closing
/// `INFO` event is emitted exactly once per invocation regardless of
/// outcome.
///
/// `f` returns `(CallToolResult, outcome_label)` where `outcome_label`
/// is either `"ok"` or the PascalCase `ErrorCategory` variant name.
pub async fn instrument_call<F, Fut>(steam_id: String, f: F) -> CallToolResult
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = (CallToolResult, &'static str)>,
{
    let request_id = Uuid::new_v4();
    let started_at = Utc::now();
    let start = Instant::now();
    let (result, outcome) = f().await;
    let duration_ms = start.elapsed().as_millis() as u64;
    tracing::info!(
        request_id = %request_id,
        tool_name = TOOL_NAME,
        steam_id = %steam_id,
        outcome = outcome,
        duration_ms = duration_ms,
        started_at = %started_at.to_rfc3339(),
        "steam_games tool invocation"
    );
    result
}
