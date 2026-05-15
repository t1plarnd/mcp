//! Clap argument definitions for `steam-cli` (T033).

use clap::{Parser, ValueEnum};

/// Output format selector for `--format`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    /// Line-oriented, ANSI-free, human-readable table on stdout.
    Human,
    /// Single JSON document matching the `SteamGamesResult` schema.
    Json,
}

/// Top-level CLI invocation.
#[derive(Debug, Parser)]
#[command(
    name = "steam-cli",
    version,
    about = "Look up a Steam user's owned-games library from the terminal.",
    long_about = "Look up a Steam user's owned-games library from the terminal.

Required environment variables:
  STEAM_API_KEY    Steam Web API key. Must not be passed as a CLI
                   argument (would leak into shell history).

Optional environment variables:
  RUST_LOG         tracing-subscriber filter (overrides --verbose).
  STEAM_HTTP_TIMEOUT_MS
                   HTTP request timeout in milliseconds (default 5000).

Exit codes:
  0  success
  2  invalid Steam ID
  3  STEAM_API_KEY unset or empty
  4  profile not accessible (private or restricted)
  5  Steam upstream rate-limited the request
  6  Steam upstream returned an error
  7  network failure contacting Steam
  8  malformed upstream response

Example:
  export STEAM_API_KEY=\"$(pass show steam/web-api-key)\"
  steam-cli 76561197960287930 --format json"
)]
pub struct Args {
    /// 17-digit SteamID64 to look up.
    pub steam_id: String,

    /// Output mode.
    #[arg(long, value_enum, default_value_t = Format::Human)]
    pub format: Format,

    /// Raise stderr log level from INFO to DEBUG.
    #[arg(long)]
    pub verbose: bool,
}
