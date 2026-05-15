//! `steam-core` — domain library for the Steam Games MCP feature.
//!
//! Holds the Steam Web API client, domain types (`SteamId`,
//! `OwnedGame`, `OwnedGames`), the credential wrapper
//! (`ApiCredential`), and the canonical `ErrorCategory` / `SteamError`
//! taxonomy shared by the `steam-cli` and `steam-mcp` adapters.

mod api_key;
mod client;
mod error;
mod model;

pub use api_key::ApiCredential;
pub use client::{SteamClient, DEFAULT_BASE_URL};
pub use error::{ErrorCategory, SteamError};
pub use model::{OwnedGame, OwnedGames, SteamId, STEAM_ID_LOWER_BOUND};
