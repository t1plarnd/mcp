//! Integration tests for `steam_core::SteamClient`.
//!
//! All HTTP traffic is served by an in-process `wiremock` instance —
//! `cargo test` MUST NOT make outbound HTTPS calls (research.md §10).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::net::TcpListener;

use serde_json::json;
use steam_core::{ApiCredential, ErrorCategory, SteamClient, SteamId};
use uuid::Uuid;
use wiremock::{
    matchers::{method, path, query_param},
    Mock, MockServer, ResponseTemplate,
};

const STEAM_ID_FIXTURE: &str = "76561197960287930";
const KEY_VALUE: &str = "ABC123DEADBEEF";

fn build_credential() -> ApiCredential {
    // Use a unique env var per call so concurrent tests do not race
    // each other on the global env table.
    let var = format!("STEAM_API_KEY_TEST_{}", Uuid::new_v4().simple());
    std::env::set_var(&var, KEY_VALUE);
    let cred = ApiCredential::from_env(&var).unwrap();
    std::env::remove_var(&var);
    cred
}

/// Stub a 200 response with `body` for the canonical `GetOwnedGames`
/// endpoint pinned to the SteamID64 fixture.
async fn stub_owned_games(server: &MockServer, body: serde_json::Value) {
    Mock::given(method("GET"))
        .and(path("/IPlayerService/GetOwnedGames/v1/"))
        .and(query_param("steamid", STEAM_ID_FIXTURE))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

/// Stub the same path with an arbitrary status and raw text body.
async fn stub_owned_games_raw(server: &MockServer, status: u16, body: &str) {
    Mock::given(method("GET"))
        .and(path("/IPlayerService/GetOwnedGames/v1/"))
        .and(query_param("steamid", STEAM_ID_FIXTURE))
        .respond_with(ResponseTemplate::new(status).set_body_string(body))
        .mount(server)
        .await;
}

async fn call(server: &MockServer) -> Result<steam_core::OwnedGames, steam_core::SteamError> {
    let client = SteamClient::with_base_url(server.uri()).unwrap();
    let cred = build_credential();
    let id = SteamId::parse(STEAM_ID_FIXTURE).unwrap();
    client.get_owned_games(&cred, &id).await
}

#[tokio::test]
async fn happy_path_three_game_public_profile_decodes_all_fields() {
    let server = MockServer::start().await;

    let body = json!({
        "response": {
            "game_count": 3,
            "games": [
                {
                    "appid": 440,
                    "name": "Team Fortress 2",
                    "playtime_forever": 1234,
                    "img_icon_url": "e3f595a92552da3d664ad00277fad2107345f743",
                    "rtime_last_played": 1_700_000_000_i64
                },
                {
                    "appid": 730,
                    "name": "Counter-Strike 2",
                    "playtime_forever": 0
                },
                {
                    "appid": 570,
                    "name": "Dota 2",
                    "playtime_forever": 99,
                    "img_icon_url": "",
                    "rtime_last_played": 0
                }
            ]
        }
    });

    Mock::given(method("GET"))
        .and(path("/IPlayerService/GetOwnedGames/v1/"))
        .and(query_param("steamid", STEAM_ID_FIXTURE))
        .and(query_param("include_appinfo", "true"))
        .and(query_param("include_played_free_games", "true"))
        .and(query_param("format", "json"))
        .and(query_param("key", KEY_VALUE))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .expect(1)
        .mount(&server)
        .await;

    let client = SteamClient::with_base_url(server.uri()).unwrap();
    let cred = build_credential();
    let id = SteamId::parse(STEAM_ID_FIXTURE).unwrap();

    let games = client.get_owned_games(&cred, &id).await.unwrap();

    assert_eq!(games.steam_id, id);
    assert_eq!(games.game_count, 3);
    assert_eq!(games.games.len(), 3);

    let tf2 = &games.games[0];
    assert_eq!(tf2.app_id, 440);
    assert_eq!(tf2.name, "Team Fortress 2");
    assert_eq!(tf2.playtime_minutes, 1234);
    assert!(tf2.last_played_at.is_some());
    let icon = tf2.icon_url.as_deref().expect("tf2 has an icon hash");
    assert!(
        icon.starts_with("https://media.steampowered.com/steamcommunity/public/images/apps/440/"),
        "icon url unexpected: {icon}"
    );
    assert!(icon.ends_with(".jpg"));

    let cs2 = &games.games[1];
    assert_eq!(cs2.app_id, 730);
    assert_eq!(cs2.name, "Counter-Strike 2");
    assert_eq!(cs2.playtime_minutes, 0);
    assert_eq!(cs2.last_played_at, None);
    assert_eq!(cs2.icon_url, None);

    let dota = &games.games[2];
    assert_eq!(dota.app_id, 570);
    // Empty icon hash → None.
    assert_eq!(dota.icon_url, None);
    // rtime_last_played == 0 → None.
    assert_eq!(dota.last_played_at, None);

    // fetched_at is approximately "now" — sanity-check that it
    // serialises as RFC 3339.
    let fetched_iso = games.fetched_at.to_rfc3339();
    assert!(fetched_iso.contains('T'));
}

/// T037: `response: {}` ⇒ `ProfileNotAccessible`, distinct from a
/// 0-game public profile (covered by T043).
#[tokio::test]
async fn empty_response_object_maps_to_profile_not_accessible() {
    let server = MockServer::start().await;
    stub_owned_games(&server, json!({ "response": {} })).await;

    let err = call(&server).await.unwrap_err();
    assert_eq!(err.category, ErrorCategory::ProfileNotAccessible);
}

/// T038: HTTP 429 ⇒ `UpstreamRateLimit`.
#[tokio::test]
async fn http_429_maps_to_upstream_rate_limit() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/IPlayerService/GetOwnedGames/v1/"))
        .and(query_param("steamid", STEAM_ID_FIXTURE))
        .respond_with(ResponseTemplate::new(429))
        .mount(&server)
        .await;

    let err = call(&server).await.unwrap_err();
    assert_eq!(err.category, ErrorCategory::UpstreamRateLimit);
}

/// T039a: HTTP 500 ⇒ `UpstreamFailure`.
#[tokio::test]
async fn http_500_maps_to_upstream_failure() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/IPlayerService/GetOwnedGames/v1/"))
        .and(query_param("steamid", STEAM_ID_FIXTURE))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;

    let err = call(&server).await.unwrap_err();
    assert_eq!(err.category, ErrorCategory::UpstreamFailure);
}

/// T039b: HTTP 401 ⇒ `UpstreamFailure` (any non-2xx other than 429).
#[tokio::test]
async fn http_401_maps_to_upstream_failure() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/IPlayerService/GetOwnedGames/v1/"))
        .and(query_param("steamid", STEAM_ID_FIXTURE))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;

    let err = call(&server).await.unwrap_err();
    assert_eq!(err.category, ErrorCategory::UpstreamFailure);
}

/// T040: `game_count` ≠ `games.len()` ⇒ `MalformedUpstream`.
#[tokio::test]
async fn game_count_mismatch_maps_to_malformed_upstream() {
    let server = MockServer::start().await;
    let body = json!({
        "response": {
            "game_count": 2,
            "games": [
                { "appid": 440, "name": "Team Fortress 2", "playtime_forever": 10 }
            ]
        }
    });
    stub_owned_games(&server, body).await;

    let err = call(&server).await.unwrap_err();
    assert_eq!(err.category, ErrorCategory::MalformedUpstream);
}

/// T041: non-JSON body ⇒ `MalformedUpstream`.
#[tokio::test]
async fn non_json_body_maps_to_malformed_upstream() {
    let server = MockServer::start().await;
    stub_owned_games_raw(&server, 200, "not json at all").await;

    let err = call(&server).await.unwrap_err();
    assert_eq!(err.category, ErrorCategory::MalformedUpstream);
}

/// T042: connection refused (unreachable port) ⇒ `NetworkFailure`.
/// Allocates an ephemeral port, drops the listener so nothing is
/// accepting on it, and points the client at that port. Connect
/// returns immediately with `is_connect()` true — no timeout needed.
#[tokio::test]
async fn unreachable_port_maps_to_network_failure() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let client = SteamClient::with_base_url(format!("http://127.0.0.1:{port}")).unwrap();
    let cred = build_credential();
    let id = SteamId::parse(STEAM_ID_FIXTURE).unwrap();

    let err = client.get_owned_games(&cred, &id).await.unwrap_err();
    assert_eq!(err.category, ErrorCategory::NetworkFailure);
}

/// T043: 0-game public profile ⇒ `Ok(OwnedGames)` with empty `games`.
/// Distinct success from `ProfileNotAccessible` (T037).
#[tokio::test]
async fn zero_game_public_profile_is_success_with_empty_list() {
    let server = MockServer::start().await;
    let body = json!({ "response": { "game_count": 0, "games": [] } });
    stub_owned_games(&server, body).await;

    let games = call(&server).await.unwrap();
    assert_eq!(games.game_count, 0);
    assert!(games.games.is_empty());
}
