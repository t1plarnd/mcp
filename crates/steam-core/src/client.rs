//! HTTPS client for the Steam `GetOwnedGames` endpoint.
//!
//! The client is the single point through which `STEAM_API_KEY`
//! reaches the network. The key is appended to the request URL via
//! `url::Url::query_pairs_mut` only at send time, and is never logged,
//! formatted into trace fields, or copied into a `SteamError`.

use std::time::Duration;

use chrono::Utc;
use reqwest::{header, Client, StatusCode};
use serde::Deserialize;
use url::Url;

use crate::{
    api_key::ApiCredential,
    error::{ErrorCategory, SteamError},
    model::{OwnedGames, OwnedGamesWire, SteamId},
};

/// Public Steam Web API host.
pub const DEFAULT_BASE_URL: &str = "https://api.steampowered.com";

const ENDPOINT_PATH: &str = "/IPlayerService/GetOwnedGames/v1/";
const DEFAULT_TIMEOUT_MS: u64 = 5_000;
const TIMEOUT_ENV_VAR: &str = "STEAM_HTTP_TIMEOUT_MS";

/// Async client for `steam-core` callers.
pub struct SteamClient {
    http: Client,
    base_url: String,
}

impl SteamClient {
    /// Build a client pointed at the public Steam Web API host.
    pub fn new() -> Result<Self, SteamError> {
        Self::with_base_url(DEFAULT_BASE_URL)
    }

    /// Build a client whose Steam base URL has been overridden — used
    /// by tests to redirect the call to a `wiremock` stub.
    pub fn with_base_url(base_url: impl Into<String>) -> Result<Self, SteamError> {
        let timeout = Duration::from_millis(resolve_timeout_ms());
        let http = Client::builder()
            .timeout(timeout)
            .user_agent(concat!("steam-mcp/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|_| SteamError::new(ErrorCategory::NetworkFailure))?;
        Ok(Self {
            http,
            base_url: base_url.into(),
        })
    }

    /// Fetch the owned-games library for the given Steam ID.
    pub async fn get_owned_games(
        &self,
        key: &ApiCredential,
        steam_id: &SteamId,
    ) -> Result<OwnedGames, SteamError> {
        let url = self.build_url(key, steam_id)?;

        let response = self
            .http
            .get(url)
            .header(header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(map_request_error)?;

        let status = response.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(SteamError::new(ErrorCategory::UpstreamRateLimit));
        }
        if !status.is_success() {
            return Err(SteamError::new(ErrorCategory::UpstreamFailure));
        }

        let bytes = response.bytes().await.map_err(map_request_error)?;
        let envelope: SteamResponseEnvelope = serde_json::from_slice(&bytes)
            .map_err(|_| SteamError::new(ErrorCategory::MalformedUpstream))?;

        match envelope.response {
            OwnedGamesWire::Empty => Err(SteamError::new(ErrorCategory::ProfileNotAccessible)),
            OwnedGamesWire::Populated { game_count, games } => Ok(OwnedGames {
                steam_id: *steam_id,
                game_count,
                games,
                fetched_at: Utc::now(),
            }),
        }
    }

    fn build_url(&self, key: &ApiCredential, id: &SteamId) -> Result<Url, SteamError> {
        let base = self.base_url.trim_end_matches('/');
        let mut url = Url::parse(&format!("{base}{ENDPOINT_PATH}"))
            .map_err(|_| SteamError::new(ErrorCategory::NetworkFailure))?;
        url.query_pairs_mut()
            .append_pair("key", key.as_query_param())
            .append_pair("steamid", &id.to_string())
            .append_pair("include_appinfo", "true")
            .append_pair("include_played_free_games", "true")
            .append_pair("format", "json");
        Ok(url)
    }
}

fn resolve_timeout_ms() -> u64 {
    std::env::var(TIMEOUT_ENV_VAR)
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(DEFAULT_TIMEOUT_MS)
}

/// Map a `reqwest::Error` to the appropriate `ErrorCategory` without
/// preserving the underlying error's `Display` (which can include URL
/// or header content). Only the category and its static message
/// survive into the public `SteamError`.
fn map_request_error(err: reqwest::Error) -> SteamError {
    if err.is_timeout() || err.is_connect() || err.is_request() || err.is_body() {
        SteamError::new(ErrorCategory::NetworkFailure)
    } else if err.is_decode() {
        SteamError::new(ErrorCategory::MalformedUpstream)
    } else {
        SteamError::new(ErrorCategory::NetworkFailure)
    }
}

#[derive(Deserialize)]
struct SteamResponseEnvelope {
    response: OwnedGamesWire,
}
