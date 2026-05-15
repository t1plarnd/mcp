//! End-to-end CLI tests for `steam-cli` (US2). Each test spawns the
//! compiled binary via `assert_cmd` and points it at a `wiremock`-stubbed
//! Steam endpoint via `STEAM_API_BASE_URL`, so no test makes real
//! outbound HTTPS calls.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use assert_cmd::Command;
use serde_json::Value;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const STEAM_ID: &str = "76561197960287930";

fn three_game_body() -> Value {
    serde_json::json!({
        "response": {
            "game_count": 3,
            "games": [
                {
                    "appid": 440,
                    "name": "Team Fortress 2",
                    "playtime_forever": 120,
                    "rtime_last_played": 1_700_000_000_i64,
                    "img_icon_url": "aaaa"
                },
                {
                    "appid": 730,
                    "name": "Counter-Strike 2",
                    "playtime_forever": 3_600,
                    "rtime_last_played": 1_700_000_000_i64,
                    "img_icon_url": "bbbb"
                },
                {
                    "appid": 570,
                    "name": "Dota 2",
                    "playtime_forever": 0,
                    "rtime_last_played": 0_i64,
                    "img_icon_url": ""
                }
            ]
        }
    })
}

/// T030: `--help` advertises the positional `STEAM_ID`, the `--format`
/// flag with `json|human` values, `--verbose`, `--version`, and the
/// required `STEAM_API_KEY` environment variable.
#[test]
fn help_lists_required_args_and_env_vars() {
    let assert = Command::cargo_bin("steam-cli")
        .unwrap()
        .arg("--help")
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(
        stdout.contains("STEAM_ID"),
        "expected positional STEAM_ID in --help, got:\n{stdout}"
    );
    assert!(
        stdout.contains("--format"),
        "expected --format flag in --help, got:\n{stdout}"
    );
    assert!(
        stdout.contains("human"),
        "expected `human` value in --help, got:\n{stdout}"
    );
    assert!(
        stdout.contains("json"),
        "expected `json` value in --help, got:\n{stdout}"
    );
    assert!(
        stdout.contains("--verbose"),
        "expected --verbose in --help, got:\n{stdout}"
    );
    assert!(
        stdout.contains("STEAM_API_KEY"),
        "expected STEAM_API_KEY documented in --help, got:\n{stdout}"
    );
}

#[test]
fn version_flag_prints_crate_version() {
    Command::cargo_bin("steam-cli")
        .unwrap()
        .arg("--version")
        .assert()
        .success();
}

/// T031: happy-path `--format human` shape, against a 3-game wiremock
/// library. Asserts header + 3 tab-separated lines + exit code 0.
#[tokio::test]
async fn human_format_happy_path() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/IPlayerService/GetOwnedGames/v1/"))
        .and(query_param("steamid", STEAM_ID))
        .respond_with(ResponseTemplate::new(200).set_body_json(three_game_body()))
        .mount(&server)
        .await;

    let assert = Command::cargo_bin("steam-cli")
        .unwrap()
        .env("STEAM_API_KEY", "dummy-test-key")
        .env("STEAM_API_BASE_URL", server.uri())
        .arg(STEAM_ID)
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let expected_header = format!("Games owned by {STEAM_ID}: 3\n\n");
    assert!(
        stdout.starts_with(&expected_header),
        "stdout did not start with expected header. stdout was:\n{stdout}"
    );
    let body_after_header = &stdout[expected_header.len()..];
    let lines: Vec<&str> = body_after_header.lines().collect();
    assert_eq!(lines.len(), 3, "expected 3 game lines, got {lines:?}");
    assert_eq!(lines[0], "440\tTeam Fortress 2\t2 h");
    assert_eq!(lines[1], "730\tCounter-Strike 2\t60 h");
    assert_eq!(lines[2], "570\tDota 2\t0 h");
}

/// T032: happy-path `--format json` shape — stdout parses as JSON
/// conforming to the `SteamGamesResult` contract.
#[tokio::test]
async fn json_format_happy_path() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/IPlayerService/GetOwnedGames/v1/"))
        .and(query_param("steamid", STEAM_ID))
        .respond_with(ResponseTemplate::new(200).set_body_json(three_game_body()))
        .mount(&server)
        .await;

    let assert = Command::cargo_bin("steam-cli")
        .unwrap()
        .env("STEAM_API_KEY", "dummy-test-key")
        .env("STEAM_API_BASE_URL", server.uri())
        .args([STEAM_ID, "--format", "json"])
        .assert()
        .success();

    let stdout = assert.get_output().stdout.clone();
    let payload: Value =
        serde_json::from_slice(&stdout).expect("stdout must be a valid JSON document");

    assert_eq!(
        payload["steam_id"].as_str().expect("steam_id present"),
        STEAM_ID
    );
    assert_eq!(
        payload["game_count"]
            .as_u64()
            .expect("game_count is integer"),
        3
    );
    assert_eq!(
        payload["games"].as_array().expect("games is array").len(),
        3
    );
    let fetched_at = payload["fetched_at"]
        .as_str()
        .expect("fetched_at is string");
    chrono::DateTime::parse_from_rfc3339(fetched_at)
        .expect("fetched_at parses as RFC 3339 timestamp");
}

// ---------------------------------------------------------------
// Phase 5 (US3) — error-class coverage. Each test drives one
// `ErrorCategory` end-to-end through the CLI binary and asserts the
// exit code from `contracts/cli-contract.md` plus the kebab-case
// `error: <category>: <message>` line on stderr.
// ---------------------------------------------------------------

/// Helper: stub the `GetOwnedGames` endpoint with the given status
/// code and an empty JSON body. `stub_*` helpers keep the per-test
/// boilerplate small.
async fn stub_status(server: &MockServer, status: u16) {
    Mock::given(method("GET"))
        .and(path("/IPlayerService/GetOwnedGames/v1/"))
        .and(query_param("steamid", STEAM_ID))
        .respond_with(ResponseTemplate::new(status))
        .mount(server)
        .await;
}

/// Helper: stub the endpoint with a 200 and an arbitrary JSON body.
async fn stub_json(server: &MockServer, body: Value) {
    Mock::given(method("GET"))
        .and(path("/IPlayerService/GetOwnedGames/v1/"))
        .and(query_param("steamid", STEAM_ID))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

fn assert_stderr_error_line(stderr: &[u8], kebab_category: &str) {
    let text = String::from_utf8_lossy(stderr);
    let prefix = format!("error: {kebab_category}: ");
    assert!(
        text.lines().any(|l| l.starts_with(&prefix)),
        "expected an `{prefix}...` line on stderr, got:\n{text}"
    );
}

/// T044a: `InvalidIdentifier` — 16-digit input → exit code 2.
#[test]
fn exit_code_invalid_identifier() {
    let assert = Command::cargo_bin("steam-cli")
        .unwrap()
        .env("STEAM_API_KEY", "dummy-test-key")
        // 16 digits — rejected by SteamId::parse before any HTTP call.
        .arg("1234567890123456")
        .assert()
        .code(2);
    assert_stderr_error_line(&assert.get_output().stderr, "invalid-identifier");
}

/// T044b: `MissingCredentials` — `STEAM_API_KEY` unset → exit code 3.
#[test]
fn exit_code_missing_credentials() {
    let assert = Command::cargo_bin("steam-cli")
        .unwrap()
        .env_remove("STEAM_API_KEY")
        .arg(STEAM_ID)
        .assert()
        .code(3);
    assert_stderr_error_line(&assert.get_output().stderr, "missing-credentials");
}

/// T044c: `ProfileNotAccessible` — Steam returns `response: {}` →
/// exit code 4.
#[tokio::test]
async fn exit_code_profile_not_accessible() {
    let server = MockServer::start().await;
    stub_json(&server, serde_json::json!({ "response": {} })).await;

    let assert = Command::cargo_bin("steam-cli")
        .unwrap()
        .env("STEAM_API_KEY", "dummy-test-key")
        .env("STEAM_API_BASE_URL", server.uri())
        .arg(STEAM_ID)
        .assert()
        .code(4);
    assert_stderr_error_line(&assert.get_output().stderr, "profile-not-accessible");
}

/// T044d: `UpstreamRateLimit` — HTTP 429 → exit code 5.
#[tokio::test]
async fn exit_code_upstream_rate_limit() {
    let server = MockServer::start().await;
    stub_status(&server, 429).await;

    let assert = Command::cargo_bin("steam-cli")
        .unwrap()
        .env("STEAM_API_KEY", "dummy-test-key")
        .env("STEAM_API_BASE_URL", server.uri())
        .arg(STEAM_ID)
        .assert()
        .code(5);
    assert_stderr_error_line(&assert.get_output().stderr, "upstream-rate-limit");
}

/// T044e: `UpstreamFailure` — HTTP 500 → exit code 6.
#[tokio::test]
async fn exit_code_upstream_failure() {
    let server = MockServer::start().await;
    stub_status(&server, 500).await;

    let assert = Command::cargo_bin("steam-cli")
        .unwrap()
        .env("STEAM_API_KEY", "dummy-test-key")
        .env("STEAM_API_BASE_URL", server.uri())
        .arg(STEAM_ID)
        .assert()
        .code(6);
    assert_stderr_error_line(&assert.get_output().stderr, "upstream-failure");
}

/// T044f: `NetworkFailure` — unreachable port → exit code 7.
/// Allocate an ephemeral port and drop the listener so connect fails
/// immediately without a timeout wait.
#[test]
fn exit_code_network_failure() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let assert = Command::cargo_bin("steam-cli")
        .unwrap()
        .env("STEAM_API_KEY", "dummy-test-key")
        .env("STEAM_API_BASE_URL", format!("http://127.0.0.1:{port}"))
        .arg(STEAM_ID)
        .assert()
        .code(7);
    assert_stderr_error_line(&assert.get_output().stderr, "network-failure");
}

/// T044g: `MalformedUpstream` — `game_count` ≠ `games.len()` → exit
/// code 8.
#[tokio::test]
async fn exit_code_malformed_upstream() {
    let server = MockServer::start().await;
    let body = serde_json::json!({
        "response": {
            "game_count": 2,
            "games": [
                { "appid": 440, "name": "Team Fortress 2", "playtime_forever": 10 }
            ]
        }
    });
    stub_json(&server, body).await;

    let assert = Command::cargo_bin("steam-cli")
        .unwrap()
        .env("STEAM_API_KEY", "dummy-test-key")
        .env("STEAM_API_BASE_URL", server.uri())
        .arg(STEAM_ID)
        .assert()
        .code(8);
    assert_stderr_error_line(&assert.get_output().stderr, "malformed-upstream");
}

/// T045: the Steam API key MUST NOT appear in stdout or stderr under
/// any circumstance, even on a forced upstream failure.
#[tokio::test]
async fn api_key_is_never_echoed_to_stdout_or_stderr() {
    const SECRET: &str = "ABC123DEADBEEF";

    let server = MockServer::start().await;
    stub_status(&server, 500).await;

    let assert = Command::cargo_bin("steam-cli")
        .unwrap()
        .env("STEAM_API_KEY", SECRET)
        .env("STEAM_API_BASE_URL", server.uri())
        .arg(STEAM_ID)
        .assert()
        .code(6);

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).into_owned();
    assert!(
        !stdout.contains(SECRET),
        "STEAM_API_KEY leaked to stdout:\n{stdout}"
    );
    assert!(
        !stderr.contains(SECRET),
        "STEAM_API_KEY leaked to stderr:\n{stderr}"
    );
}
