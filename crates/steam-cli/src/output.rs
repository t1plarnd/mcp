//! Stdout formatters for `steam-cli` (T034). Both formats are written
//! through `dyn Write` so the unit/integration tests can capture them
//! into a buffer; `main.rs` passes a locked stdout handle.

use std::io::{self, Write};

use chrono::{DateTime, Utc};
use serde::Serialize;
use steam_core::OwnedGames;

/// Wire shape mirroring `SteamGamesResult` in
/// `contracts/mcp-tool-schema.json`. Borrowing here keeps the CLI path
/// byte-compatible with the MCP `SteamGamesResult` without forcing
/// callers to own a clone of the library.
#[derive(Serialize)]
struct SteamGamesResult<'a> {
    steam_id: String,
    game_count: u32,
    games: Vec<OwnedGameOut<'a>>,
    fetched_at: DateTime<Utc>,
}

#[derive(Serialize)]
struct OwnedGameOut<'a> {
    app_id: u32,
    name: &'a str,
    playtime_minutes: u32,
    last_played_at: Option<DateTime<Utc>>,
    icon_url: Option<&'a str>,
}

/// Emit the human contract from `contracts/cli-contract.md`:
/// `Games owned by <ID>: <COUNT>\n\n<APP_ID>\t<NAME>\t<HOURS> h\n` per
/// game. `<HOURS>` is `playtime_minutes / 60`, integer-truncated.
pub fn write_human<W: Write + ?Sized>(w: &mut W, games: &OwnedGames) -> io::Result<()> {
    writeln!(w, "Games owned by {}: {}", games.steam_id, games.game_count)?;
    writeln!(w)?;
    for g in &games.games {
        let hours = g.playtime_minutes / 60;
        writeln!(w, "{}\t{}\t{} h", g.app_id, g.name, hours)?;
    }
    Ok(())
}

/// Emit a single JSON document conforming to `SteamGamesResult`,
/// terminated by `\n`.
pub fn write_json<W: Write + ?Sized>(w: &mut W, games: &OwnedGames) -> io::Result<()> {
    let payload = SteamGamesResult {
        steam_id: games.steam_id.to_string(),
        game_count: games.game_count,
        games: games
            .games
            .iter()
            .map(|g| OwnedGameOut {
                app_id: g.app_id,
                name: &g.name,
                playtime_minutes: g.playtime_minutes,
                last_played_at: g.last_played_at,
                icon_url: g.icon_url.as_deref(),
            })
            .collect(),
        fetched_at: games.fetched_at,
    };
    serde_json::to_writer(&mut *w, &payload).map_err(io::Error::other)?;
    writeln!(w)?;
    Ok(())
}
