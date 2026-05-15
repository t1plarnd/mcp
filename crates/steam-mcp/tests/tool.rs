//! In-process MCP integration tests for the `steam_games` tool.
//!
//! The MCP server runs over an in-memory duplex transport while the
//! Steam Web API is replaced with a local `wiremock` instance via
//! `STEAM_API_BASE_URL`. Tests are serialized through `ENV_LOCK`
//! because they mutate process-global env vars.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;

use chrono::DateTime;
use rmcp::{
    model::{CallToolRequestParam, ClientInfo, Tool},
    service::{RoleClient, RunningService},
    ClientHandler, ServiceExt,
};
use serde_json::{json, Value};
use tokio::task::JoinHandle;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use steam_mcp::server::SteamMcpServer;

mod common;

use common::{captured_events, install_capture_layer, ENV_LOCK};

const VALID_STEAM_ID: &str = "76561197960287930";

/// Recursively scan a JSON schema fragment + the root schema's
/// `definitions`/`$defs` for an `enum` array of strings.
fn extract_enum_values(fragment: &Value, root: &serde_json::Map<String, Value>) -> Vec<String> {
    let mut out = Vec::new();
    walk_for_enum(fragment, root, &mut out);
    out
}

fn walk_for_enum(value: &Value, root: &serde_json::Map<String, Value>, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let Some(arr) = map.get("enum").and_then(Value::as_array) {
                for v in arr {
                    if let Some(s) = v.as_str() {
                        out.push(s.to_string());
                    }
                }
            }
            if let Some(reference) = map.get("$ref").and_then(Value::as_str) {
                if let Some(name) = reference
                    .strip_prefix("#/definitions/")
                    .or_else(|| reference.strip_prefix("#/$defs/"))
                {
                    let bucket = root
                        .get("definitions")
                        .or_else(|| root.get("$defs"))
                        .and_then(Value::as_object);
                    if let Some(def) = bucket.and_then(|b| b.get(name)) {
                        walk_for_enum(def, root, out);
                    }
                }
            }
            for (k, v) in map {
                if k == "$ref" || k == "enum" {
                    continue;
                }
                walk_for_enum(v, root, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                walk_for_enum(v, root, out);
            }
        }
        _ => {}
    }
}

/// Returns the parsed `tools/list` entry for `steam_games`.
async fn list_steam_games_tool(client: &RunningService<RoleClient, DummyClient>) -> Tool {
    let list = client
        .list_tools(Default::default())
        .await
        .expect("tools/list failed");
    list.tools
        .into_iter()
        .find(|t| t.name == "steam_games")
        .expect("steam_games tool should be registered")
}

/// Spin up an MCP server bound to a duplex stream + a thin client.
/// The caller is responsible for shutting the client and joining the
/// server task (see `Shutdown::drop`).
async fn spawn_server() -> Spawned {
    let (server_io, client_io) = tokio::io::duplex(64 * 1024);
    let server = SteamMcpServer::new();
    let server_task = tokio::spawn(async move {
        let svc = server.serve(server_io).await?;
        svc.waiting().await?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
    });
    let client = DummyClient
        .serve(client_io)
        .await
        .expect("client serve failed");
    Spawned {
        client,
        server_task,
    }
}

struct Spawned {
    client: RunningService<RoleClient, DummyClient>,
    server_task: JoinHandle<Result<(), Box<dyn std::error::Error + Send + Sync>>>,
}

impl Spawned {
    async fn shutdown(self) {
        let Self {
            client,
            server_task,
        } = self;
        let _ = client.cancel().await;
        let _ = server_task.await;
    }
}

#[derive(Debug, Clone)]
struct DummyClient;

impl ClientHandler for DummyClient {
    fn get_info(&self) -> ClientInfo {
        ClientInfo::default()
    }
}

fn synth_games_response(count: usize) -> Value {
    let games: Vec<Value> = (0..count)
        .map(|i| {
            json!({
                "appid": 1_000_000 + i as u64,
                "name": format!("Game #{i}"),
                "playtime_forever": (i as u32) * 5,
                "rtime_last_played": 1_700_000_000_i64,
                "img_icon_url": "deadbeefcafe",
            })
        })
        .collect();
    json!({
        "response": {
            "game_count": count,
            "games": games,
        }
    })
}

async fn stub_get_owned_games(server: &MockServer, body: Value) {
    Mock::given(method("GET"))
        .and(path("/IPlayerService/GetOwnedGames/v1/"))
        .and(query_param("steamid", VALID_STEAM_ID))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

/// Acquire `ENV_LOCK`, set the Steam env vars, return a guard that
/// restores them on drop.
struct EnvGuard {
    _lock: std::sync::MutexGuard<'static, ()>,
    prev_key: Option<String>,
    prev_base: Option<String>,
}

impl EnvGuard {
    fn install(base_url: &str) -> Self {
        let lock = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let prev_key = std::env::var("STEAM_API_KEY").ok();
        let prev_base = std::env::var("STEAM_API_BASE_URL").ok();
        std::env::set_var("STEAM_API_KEY", "test-key-123");
        std::env::set_var("STEAM_API_BASE_URL", base_url);
        Self {
            _lock: lock,
            prev_key,
            prev_base,
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match &self.prev_key {
            Some(v) => std::env::set_var("STEAM_API_KEY", v),
            None => std::env::remove_var("STEAM_API_KEY"),
        }
        match &self.prev_base {
            Some(v) => std::env::set_var("STEAM_API_BASE_URL", v),
            None => std::env::remove_var("STEAM_API_BASE_URL"),
        }
    }
}

// T020
#[tokio::test(flavor = "multi_thread")]
async fn tools_list_returns_steam_games_with_expected_schema() {
    install_capture_layer();
    let mock = MockServer::start().await;
    let _env = EnvGuard::install(&mock.uri());
    let spawned = spawn_server().await;

    let tool = list_steam_games_tool(&spawned.client).await;

    assert_eq!(tool.name, "steam_games");
    let desc = tool.description.as_deref().unwrap_or("");
    assert!(
        desc.contains("games owned by a Steam user"),
        "unexpected description: {desc}"
    );

    let schema: &serde_json::Map<String, Value> = tool.input_schema.as_ref();
    assert_eq!(
        schema.get("type").and_then(Value::as_str),
        Some("object"),
        "input schema type"
    );
    let props = schema
        .get("properties")
        .and_then(Value::as_object)
        .expect("properties");
    let steam_id = props
        .get("steam_id")
        .and_then(Value::as_object)
        .expect("steam_id property");
    assert_eq!(
        steam_id.get("pattern").and_then(Value::as_str),
        Some("^[0-9]{17}$"),
        "steam_id should carry the SteamID64 regex"
    );

    let required = schema
        .get("required")
        .and_then(Value::as_array)
        .expect("required");
    assert!(
        required.iter().any(|v| v.as_str() == Some("steam_id")),
        "steam_id should be required"
    );

    assert_eq!(
        schema.get("additionalProperties").and_then(Value::as_bool),
        Some(false),
        "additionalProperties must be false"
    );

    let format = props.get("format").expect("format property");
    let names: Vec<String> = extract_enum_values(format, schema);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    assert!(names.contains(&"json"), "format enum should contain `json`");
    assert!(
        names.contains(&"summary"),
        "format enum should contain `summary`"
    );

    spawned.shutdown().await;
}

// T021
#[tokio::test(flavor = "multi_thread")]
async fn tools_call_happy_path_returns_steam_games_result() {
    install_capture_layer();
    let mock = MockServer::start().await;
    stub_get_owned_games(&mock, synth_games_response(3)).await;
    let _env = EnvGuard::install(&mock.uri());
    let spawned = spawn_server().await;

    let res = spawned
        .client
        .call_tool(CallToolRequestParam {
            name: "steam_games".into(),
            arguments: json!({ "steam_id": VALID_STEAM_ID }).as_object().cloned(),
        })
        .await
        .expect("call_tool should succeed");

    assert_ne!(res.is_error, Some(true), "tool should return success");
    let text = res
        .content
        .first()
        .and_then(|c| c.raw.as_text())
        .map(|t| t.text.clone())
        .expect("expected text content");

    let payload: Value = serde_json::from_str(&text).expect("payload should be valid JSON");
    let payload = payload.as_object().expect("payload object");
    assert_eq!(
        payload.get("steam_id").and_then(Value::as_str),
        Some(VALID_STEAM_ID),
        "steam_id echoed"
    );
    assert_eq!(
        payload.get("game_count").and_then(Value::as_u64),
        Some(3),
        "game_count == 3"
    );
    let games = payload
        .get("games")
        .and_then(Value::as_array)
        .expect("games array");
    assert_eq!(games.len(), 3, "games length matches");

    let fetched_at = payload
        .get("fetched_at")
        .and_then(Value::as_str)
        .expect("fetched_at");
    DateTime::parse_from_rfc3339(fetched_at).expect("fetched_at is RFC 3339");

    spawned.shutdown().await;
}

// T022
#[tokio::test(flavor = "multi_thread")]
async fn tools_call_handles_1000_game_payload() {
    install_capture_layer();
    let mock = MockServer::start().await;
    stub_get_owned_games(&mock, synth_games_response(1000)).await;
    let _env = EnvGuard::install(&mock.uri());
    let spawned = spawn_server().await;

    let res = spawned
        .client
        .call_tool(CallToolRequestParam {
            name: "steam_games".into(),
            arguments: json!({ "steam_id": VALID_STEAM_ID }).as_object().cloned(),
        })
        .await
        .expect("call_tool should succeed for 1000-game payload");

    let text = res
        .content
        .first()
        .and_then(|c| c.raw.as_text())
        .map(|t| t.text.clone())
        .expect("expected text content");

    let payload: Value = serde_json::from_str(&text).expect("payload should be valid JSON");
    assert_eq!(
        payload.get("game_count").and_then(Value::as_u64),
        Some(1000),
        "game_count must equal 1000 (FR-012)"
    );
    let games = payload
        .get("games")
        .and_then(Value::as_array)
        .expect("games array");
    assert_eq!(
        games.len(),
        1000,
        "games array must not be truncated for 1000-entry libraries"
    );

    spawned.shutdown().await;
}

// T023
#[tokio::test(flavor = "multi_thread")]
async fn tools_call_emits_structured_tracing_event() {
    install_capture_layer();

    let mock = MockServer::start().await;
    stub_get_owned_games(&mock, synth_games_response(2)).await;
    let _env = EnvGuard::install(&mock.uri());
    // Clear AFTER taking ENV_LOCK so concurrent tests can't leak events.
    captured_events().lock().unwrap().clear();
    let spawned = spawn_server().await;

    spawned
        .client
        .call_tool(CallToolRequestParam {
            name: "steam_games".into(),
            arguments: json!({ "steam_id": VALID_STEAM_ID }).as_object().cloned(),
        })
        .await
        .expect("call_tool should succeed");

    // Give the closing span time to flush.
    tokio::task::yield_now().await;

    let events: Vec<HashMap<String, String>> = captured_events()
        .lock()
        .unwrap()
        .iter()
        .filter(|e| e.get("tool_name").map(String::as_str) == Some("steam_games"))
        .cloned()
        .collect();
    assert_eq!(
        events.len(),
        1,
        "expected exactly one steam_games invocation event, got {events:?}"
    );
    let event = &events[0];
    for field in [
        "request_id",
        "tool_name",
        "steam_id",
        "outcome",
        "duration_ms",
        "started_at",
    ] {
        assert!(
            event.contains_key(field),
            "field {field} missing from event: {event:?}"
        );
    }
    assert_eq!(event.get("outcome").map(String::as_str), Some("ok"));
    assert_eq!(
        event.get("steam_id").map(String::as_str),
        Some(VALID_STEAM_ID)
    );
    assert_eq!(
        event.get("tool_name").map(String::as_str),
        Some("steam_games")
    );

    for forbidden in ["key", "api_key", "STEAM_API_KEY"] {
        assert!(
            !event.contains_key(forbidden),
            "event must not contain {forbidden} field"
        );
    }

    spawned.shutdown().await;
}

// ---------------------------------------------------------------
// Phase 5 (US3) — error-path coverage.
// ---------------------------------------------------------------

/// Stub the canonical `GetOwnedGames` endpoint with a 200 + JSON body.
/// Mirrors `stub_get_owned_games` but takes an arbitrary body.
async fn stub_get_owned_games_status(server: &MockServer, status: u16, body: Option<Value>) {
    let mut tmpl = ResponseTemplate::new(status);
    if let Some(b) = body {
        tmpl = tmpl.set_body_json(b);
    }
    Mock::given(method("GET"))
        .and(path("/IPlayerService/GetOwnedGames/v1/"))
        .and(query_param("steamid", VALID_STEAM_ID))
        .respond_with(tmpl)
        .mount(server)
        .await;
}

async fn stub_get_owned_games_raw(server: &MockServer, status: u16, body: &str) {
    Mock::given(method("GET"))
        .and(path("/IPlayerService/GetOwnedGames/v1/"))
        .and(query_param("steamid", VALID_STEAM_ID))
        .respond_with(ResponseTemplate::new(status).set_body_string(body))
        .mount(server)
        .await;
}

/// Extract the JSON `ErrorEnvelope` from a `CallToolResult` whose
/// `is_error` is true and whose first content item is the envelope as
/// text. Returns the `(category, message)` pair.
fn parse_envelope(res: &rmcp::model::CallToolResult) -> (String, String) {
    assert_eq!(
        res.is_error,
        Some(true),
        "tool should return is_error=true for known failure categories"
    );
    let text = res
        .content
        .first()
        .and_then(|c| c.raw.as_text())
        .map(|t| t.text.clone())
        .expect("expected text content");
    let payload: Value = serde_json::from_str(&text).expect("envelope must be valid JSON");
    let err = payload
        .get("error")
        .and_then(Value::as_object)
        .expect("`error` object present in envelope");
    let category = err
        .get("category")
        .and_then(Value::as_str)
        .expect("`category` string in envelope")
        .to_string();
    let message = err
        .get("message")
        .and_then(Value::as_str)
        .expect("`message` string in envelope")
        .to_string();
    (category, message)
}

/// T046: a 16-digit `steam_id` is rejected at the MCP schema boundary
/// (category `SchemaValidation`) and the Steam upstream is NOT hit.
#[tokio::test(flavor = "multi_thread")]
async fn schema_rejection_for_short_steam_id() {
    install_capture_layer();
    let mock = MockServer::start().await;
    // No stub mounted; any incoming request would yield a wiremock 404.
    let _env = EnvGuard::install(&mock.uri());
    let spawned = spawn_server().await;

    let res = spawned
        .client
        .call_tool(CallToolRequestParam {
            name: "steam_games".into(),
            arguments: json!({ "steam_id": "1234567890123456" })
                .as_object()
                .cloned(),
        })
        .await
        .expect("call_tool transport should succeed");

    let (category, _message) = parse_envelope(&res);
    assert_eq!(category, "SchemaValidation");

    let received = mock.received_requests().await.unwrap_or_default();
    assert!(
        received.is_empty(),
        "Steam upstream MUST NOT be hit on SchemaValidation, got {} request(s)",
        received.len()
    );

    spawned.shutdown().await;
}

/// T047: extra/unknown argument keys are rejected at the MCP schema
/// boundary (`deny_unknown_fields` + `additionalProperties: false`);
/// the Steam upstream is NOT hit.
#[tokio::test(flavor = "multi_thread")]
async fn schema_rejection_for_unknown_argument() {
    install_capture_layer();
    let mock = MockServer::start().await;
    let _env = EnvGuard::install(&mock.uri());
    let spawned = spawn_server().await;

    let res = spawned
        .client
        .call_tool(CallToolRequestParam {
            name: "steam_games".into(),
            arguments: json!({ "steam_id": VALID_STEAM_ID, "extra": true })
                .as_object()
                .cloned(),
        })
        .await
        .expect("call_tool transport should succeed");

    let (category, _message) = parse_envelope(&res);
    assert_eq!(category, "SchemaValidation");

    let received = mock.received_requests().await.unwrap_or_default();
    assert!(
        received.is_empty(),
        "Steam upstream MUST NOT be hit on SchemaValidation, got {} request(s)",
        received.len()
    );

    spawned.shutdown().await;
}

/// Variant of `EnvGuard` that holds `ENV_LOCK` while leaving
/// `STEAM_API_KEY` *unset* — needed by T048a so the handler can
/// reach the `MissingCredentials` branch. Wraps the `MutexGuard` in a
/// struct (same pattern as `EnvGuard`) so `clippy::await_holding_lock`
/// does not fire across the test's `.await` points.
struct UnsetKeyEnvGuard {
    _lock: std::sync::MutexGuard<'static, ()>,
    prev_key: Option<String>,
    prev_base: Option<String>,
}

impl UnsetKeyEnvGuard {
    fn install(base_url: &str) -> Self {
        let lock = common::ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let prev_key = std::env::var("STEAM_API_KEY").ok();
        let prev_base = std::env::var("STEAM_API_BASE_URL").ok();
        std::env::remove_var("STEAM_API_KEY");
        std::env::set_var("STEAM_API_BASE_URL", base_url);
        Self {
            _lock: lock,
            prev_key,
            prev_base,
        }
    }
}

impl Drop for UnsetKeyEnvGuard {
    fn drop(&mut self) {
        match &self.prev_key {
            Some(v) => std::env::set_var("STEAM_API_KEY", v),
            None => std::env::remove_var("STEAM_API_KEY"),
        }
        match &self.prev_base {
            Some(v) => std::env::set_var("STEAM_API_BASE_URL", v),
            None => std::env::remove_var("STEAM_API_BASE_URL"),
        }
    }
}

/// T048a: `MissingCredentials` — `STEAM_API_KEY` unset → envelope
/// category `MissingCredentials`.
#[tokio::test(flavor = "multi_thread")]
async fn envelope_missing_credentials() {
    install_capture_layer();
    let mock = MockServer::start().await;
    let _env = UnsetKeyEnvGuard::install(&mock.uri());

    let spawned = spawn_server().await;
    let res = spawned
        .client
        .call_tool(CallToolRequestParam {
            name: "steam_games".into(),
            arguments: json!({ "steam_id": VALID_STEAM_ID }).as_object().cloned(),
        })
        .await
        .expect("call_tool should succeed");

    let (category, _) = parse_envelope(&res);
    assert_eq!(category, "MissingCredentials");

    spawned.shutdown().await;
}

/// T048b: `ProfileNotAccessible` — `response: {}` from Steam.
#[tokio::test(flavor = "multi_thread")]
async fn envelope_profile_not_accessible() {
    install_capture_layer();
    let mock = MockServer::start().await;
    stub_get_owned_games_status(&mock, 200, Some(json!({ "response": {} }))).await;
    let _env = EnvGuard::install(&mock.uri());
    let spawned = spawn_server().await;

    let res = spawned
        .client
        .call_tool(CallToolRequestParam {
            name: "steam_games".into(),
            arguments: json!({ "steam_id": VALID_STEAM_ID }).as_object().cloned(),
        })
        .await
        .expect("call_tool should succeed");

    let (category, _) = parse_envelope(&res);
    assert_eq!(category, "ProfileNotAccessible");
    spawned.shutdown().await;
}

/// T048c: `UpstreamRateLimit` — HTTP 429 from Steam.
#[tokio::test(flavor = "multi_thread")]
async fn envelope_upstream_rate_limit() {
    install_capture_layer();
    let mock = MockServer::start().await;
    stub_get_owned_games_status(&mock, 429, None).await;
    let _env = EnvGuard::install(&mock.uri());
    let spawned = spawn_server().await;

    let res = spawned
        .client
        .call_tool(CallToolRequestParam {
            name: "steam_games".into(),
            arguments: json!({ "steam_id": VALID_STEAM_ID }).as_object().cloned(),
        })
        .await
        .expect("call_tool should succeed");

    let (category, _) = parse_envelope(&res);
    assert_eq!(category, "UpstreamRateLimit");
    spawned.shutdown().await;
}

/// T048d: `UpstreamFailure` — HTTP 500 from Steam.
#[tokio::test(flavor = "multi_thread")]
async fn envelope_upstream_failure() {
    install_capture_layer();
    let mock = MockServer::start().await;
    stub_get_owned_games_status(&mock, 500, None).await;
    let _env = EnvGuard::install(&mock.uri());
    let spawned = spawn_server().await;

    let res = spawned
        .client
        .call_tool(CallToolRequestParam {
            name: "steam_games".into(),
            arguments: json!({ "steam_id": VALID_STEAM_ID }).as_object().cloned(),
        })
        .await
        .expect("call_tool should succeed");

    let (category, _) = parse_envelope(&res);
    assert_eq!(category, "UpstreamFailure");
    spawned.shutdown().await;
}

/// T048e: `NetworkFailure` — unreachable upstream port.
#[tokio::test(flavor = "multi_thread")]
async fn envelope_network_failure() {
    install_capture_layer();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let _env = EnvGuard::install(&format!("http://127.0.0.1:{port}"));
    let spawned = spawn_server().await;

    let res = spawned
        .client
        .call_tool(CallToolRequestParam {
            name: "steam_games".into(),
            arguments: json!({ "steam_id": VALID_STEAM_ID }).as_object().cloned(),
        })
        .await
        .expect("call_tool should succeed");

    let (category, _) = parse_envelope(&res);
    assert_eq!(category, "NetworkFailure");
    spawned.shutdown().await;
}

/// T048f: `MalformedUpstream` — non-JSON body.
#[tokio::test(flavor = "multi_thread")]
async fn envelope_malformed_upstream() {
    install_capture_layer();
    let mock = MockServer::start().await;
    stub_get_owned_games_raw(&mock, 200, "not json at all").await;
    let _env = EnvGuard::install(&mock.uri());
    let spawned = spawn_server().await;

    let res = spawned
        .client
        .call_tool(CallToolRequestParam {
            name: "steam_games".into(),
            arguments: json!({ "steam_id": VALID_STEAM_ID }).as_object().cloned(),
        })
        .await
        .expect("call_tool should succeed");

    let (category, _) = parse_envelope(&res);
    assert_eq!(category, "MalformedUpstream");
    spawned.shutdown().await;
}
