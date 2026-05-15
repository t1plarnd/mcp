//! Domain types — `SteamId`, `OwnedGame`, `OwnedGames` — plus the
//! crate-private wire intermediate `OwnedGamesWire` used by the HTTP
//! client to parse the Steam `GetOwnedGames` response body.

use std::fmt;

use chrono::{DateTime, TimeZone, Utc};
use serde::{
    de::{self, Deserializer, Error as DeError},
    Deserialize, Serialize, Serializer,
};

use crate::error::ErrorCategory;

/// Steam's documented lower bound for individual community IDs:
/// `0x0110000100000000` = 76561197960265728.
pub const STEAM_ID_LOWER_BOUND: u64 = 76_561_197_960_265_728;

/// Defensive cap on `name` length when parsing wire data
/// (data-model.md §OwnedGame).
const MAX_NAME_LEN: usize = 256;

const ICON_URL_TEMPLATE: &str = "https://media.steampowered.com/steamcommunity/public/images/apps";

/// Wrapper around the 17-digit SteamID64 community identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SteamId(u64);

impl SteamId {
    /// Validate and construct from a textual ID. Accepts exactly 17
    /// ASCII decimal digits whose numeric value is `>=` Steam's
    /// individual-account lower bound. Anything else →
    /// `ErrorCategory::InvalidIdentifier`.
    pub fn parse(input: &str) -> Result<Self, ErrorCategory> {
        if input.len() != 17 {
            return Err(ErrorCategory::InvalidIdentifier);
        }
        if !input.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ErrorCategory::InvalidIdentifier);
        }
        let value: u64 = input
            .parse()
            .map_err(|_| ErrorCategory::InvalidIdentifier)?;
        if value < STEAM_ID_LOWER_BOUND {
            return Err(ErrorCategory::InvalidIdentifier);
        }
        Ok(Self(value))
    }

    /// Numeric value of the underlying ID.
    pub fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for SteamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:017}", self.0)
    }
}

impl Serialize for SteamId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&format_args!("{:017}", self.0))
    }
}

/// A single entry in a Steam user's library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OwnedGame {
    pub app_id: u32,
    pub name: String,
    pub playtime_minutes: u32,
    pub last_played_at: Option<DateTime<Utc>>,
    pub icon_url: Option<String>,
}

impl<'de> Deserialize<'de> for OwnedGame {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Wire {
            appid: u32,
            name: String,
            #[serde(default)]
            playtime_forever: u32,
            #[serde(default)]
            rtime_last_played: Option<i64>,
            #[serde(default)]
            img_icon_url: Option<String>,
        }

        let raw = Wire::deserialize(deserializer)?;

        let mut name = raw.name;
        if name.is_empty() {
            return Err(D::Error::custom("OwnedGame.name is empty"));
        }
        if name.len() > MAX_NAME_LEN {
            // Defensive truncation per data-model.md; truncate on a
            // valid UTF-8 boundary.
            let mut end = MAX_NAME_LEN;
            while !name.is_char_boundary(end) {
                end -= 1;
            }
            name.truncate(end);
        }

        let last_played_at = raw.rtime_last_played.and_then(|secs| {
            if secs <= 0 {
                None
            } else {
                Utc.timestamp_opt(secs, 0).single()
            }
        });

        let icon_url = raw.img_icon_url.and_then(|hash| {
            if hash.is_empty() {
                None
            } else {
                Some(format!("{}/{}/{}.jpg", ICON_URL_TEMPLATE, raw.appid, hash))
            }
        });

        Ok(OwnedGame {
            app_id: raw.appid,
            name,
            playtime_minutes: raw.playtime_forever,
            last_played_at,
            icon_url,
        })
    }
}

/// Successful library-retrieval result. `steam_id` and `fetched_at`
/// are attached by the HTTP client, not parsed from the wire.
#[derive(Debug, Clone, Serialize)]
pub struct OwnedGames {
    pub steam_id: SteamId,
    pub game_count: u32,
    pub games: Vec<OwnedGame>,
    pub fetched_at: DateTime<Utc>,
}

/// Wire-side intermediate for the inner `response` body of the
/// `GetOwnedGames` Steam endpoint. Crate-private — only the HTTP
/// client constructs `OwnedGames` from this.
#[derive(Debug)]
pub(crate) enum OwnedGamesWire {
    /// `response: {}` — Steam's signal for an inaccessible (private
    /// or restricted) profile.
    Empty,
    /// `response: { "game_count": N, "games": [...] }`. The
    /// invariant `game_count == games.len()` is enforced inside
    /// `Deserialize`.
    Populated {
        game_count: u32,
        games: Vec<OwnedGame>,
    },
}

impl<'de> Deserialize<'de> for OwnedGamesWire {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            #[serde(default)]
            game_count: Option<u32>,
            #[serde(default)]
            games: Option<Vec<OwnedGame>>,
        }

        let raw = Raw::deserialize(deserializer)?;

        match (raw.game_count, raw.games) {
            (None, None) => Ok(OwnedGamesWire::Empty),
            (Some(game_count), Some(games)) => {
                if (game_count as usize) != games.len() {
                    return Err(D::Error::custom("game_count does not match games.len()"));
                }
                Ok(OwnedGamesWire::Populated { game_count, games })
            }
            _ => Err(<D::Error as de::Error>::custom(
                "Steam response body is partial",
            )),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn steam_id_accepts_canonical_17_digit() {
        let id = SteamId::parse("76561197960287930").unwrap();
        assert_eq!(id.as_u64(), 76561197960287930);
        assert_eq!(id.to_string(), "76561197960287930");
    }

    #[test]
    fn steam_id_rejects_16_digits() {
        let err = SteamId::parse("7656119796028793").unwrap_err();
        assert_eq!(err, ErrorCategory::InvalidIdentifier);
    }

    #[test]
    fn steam_id_rejects_18_digits() {
        let err = SteamId::parse("765611979602879301").unwrap_err();
        assert_eq!(err, ErrorCategory::InvalidIdentifier);
    }

    #[test]
    fn steam_id_rejects_leading_whitespace() {
        let err = SteamId::parse(" 7656119796028793").unwrap_err();
        assert_eq!(err, ErrorCategory::InvalidIdentifier);
    }

    #[test]
    fn steam_id_rejects_trailing_whitespace() {
        let err = SteamId::parse("76561197960287930 ").unwrap_err();
        assert_eq!(err, ErrorCategory::InvalidIdentifier);
    }

    #[test]
    fn steam_id_rejects_non_ascii_digit() {
        // U+FF11 is the fullwidth digit '1'; 17 code units' worth
        // would not match the ASCII-only rule.
        let err = SteamId::parse("７6561197960287930").unwrap_err();
        assert_eq!(err, ErrorCategory::InvalidIdentifier);
    }

    #[test]
    fn steam_id_rejects_below_lower_bound() {
        // 17 ASCII digits, but numerically below
        // 76561197960265728 → rejected.
        let err = SteamId::parse("00000000000000001").unwrap_err();
        assert_eq!(err, ErrorCategory::InvalidIdentifier);
    }

    #[test]
    fn steam_id_accepts_exact_lower_bound() {
        let id = SteamId::parse("76561197960265728").unwrap();
        assert_eq!(id.as_u64(), STEAM_ID_LOWER_BOUND);
    }

    #[test]
    fn owned_games_wire_rejects_count_mismatch() {
        let body = json!({
            "game_count": 2,
            "games": [
                { "appid": 440, "name": "Team Fortress 2", "playtime_forever": 10 }
            ]
        });
        let err = serde_json::from_value::<OwnedGamesWire>(body).unwrap_err();
        assert!(
            err.to_string().contains("game_count"),
            "expected mismatch message, got: {err}"
        );
    }

    #[test]
    fn owned_games_wire_accepts_zero_games_public_profile() {
        let body = json!({ "game_count": 0, "games": [] });
        let wire: OwnedGamesWire = serde_json::from_value(body).unwrap();
        match wire {
            OwnedGamesWire::Populated { game_count, games } => {
                assert_eq!(game_count, 0);
                assert!(games.is_empty());
            }
            OwnedGamesWire::Empty => panic!("expected Populated, got Empty"),
        }
    }

    #[test]
    fn owned_games_wire_treats_empty_object_as_empty_variant() {
        let body = json!({});
        let wire: OwnedGamesWire = serde_json::from_value(body).unwrap();
        assert!(matches!(wire, OwnedGamesWire::Empty));
    }

    #[test]
    fn owned_game_maps_wire_fields() {
        let body = json!({
            "appid": 440,
            "name": "Team Fortress 2",
            "playtime_forever": 1234,
            "rtime_last_played": 1_700_000_000_i64,
            "img_icon_url": "e3f595a92552da3d664ad00277fad2107345f743"
        });
        let game: OwnedGame = serde_json::from_value(body).unwrap();
        assert_eq!(game.app_id, 440);
        assert_eq!(game.name, "Team Fortress 2");
        assert_eq!(game.playtime_minutes, 1234);
        assert!(game.last_played_at.is_some());
        assert_eq!(
            game.icon_url.as_deref(),
            Some(
                "https://media.steampowered.com/steamcommunity/public/images/apps/\
                 440/e3f595a92552da3d664ad00277fad2107345f743.jpg"
            )
        );
    }

    #[test]
    fn owned_game_handles_missing_optionals() {
        let body = json!({
            "appid": 730,
            "name": "Counter-Strike 2"
        });
        let game: OwnedGame = serde_json::from_value(body).unwrap();
        assert_eq!(game.playtime_minutes, 0);
        assert_eq!(game.last_played_at, None);
        assert_eq!(game.icon_url, None);
    }
}
