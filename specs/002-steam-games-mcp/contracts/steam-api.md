# Upstream Contract — Steam Web API `GetOwnedGames`

Reference for the **only** upstream interface this feature consumes.
Captured here so that mocks (`wiremock` fixtures), data-model decisions,
and error-category mappings can be reviewed against a single source.

This document does NOT redefine Steam's public API — it pins the
subset of fields, query parameters, and response shapes that
`steam-core` relies on. If Steam later changes any of these, the
follow-up work goes in this file first, then propagates to
`steam-core::client`, the `wiremock` fixtures, and the integration
tests.

## Endpoint

```text
GET https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/
```

## Request — query parameters

| Parameter | Required | Source | Notes |
|-----------|:--------:|--------|-------|
| `key` | yes | `STEAM_API_KEY` env var | Never logged. Sent via the `url` crate's query encoder, never string-formatted into a log URL. |
| `steamid` | yes | `SteamGamesArgs.steam_id` | 17-digit SteamID64. |
| `include_appinfo` | yes | constant `true` | Required to receive the `name` field. |
| `include_played_free_games` | yes | constant `true` | Required for libraries that mix purchased + free-played titles. |
| `format` | yes | constant `json` | Forces JSON over the default VDF. |

The HTTP client MUST set a `User-Agent` of the form
`steam-mcp/<crate-version>`, an `Accept: application/json` header, and
a request timeout of 5 s (aligns with SC-001's end-to-end budget).

## Response — success (public profile, ≥0 games)

```json
{
  "response": {
    "game_count": 2,
    "games": [
      {
        "appid": 440,
        "name": "Team Fortress 2",
        "playtime_forever": 1234,
        "img_icon_url": "e3f595a92552da3d664ad00277fad2107345f743",
        "rtime_last_played": 1700000000
      },
      {
        "appid": 730,
        "name": "Counter-Strike 2",
        "playtime_forever": 0
      }
    ]
  }
}
```

### Field handling

| Wire field | Maps to | Notes |
|------------|---------|-------|
| `response.game_count` | `OwnedGames.game_count` | If absent → `MalformedUpstream`. |
| `response.games[].appid` | `OwnedGame.app_id` | Missing → `MalformedUpstream`. |
| `response.games[].name` | `OwnedGame.name` | Missing → `MalformedUpstream` (we requested `include_appinfo=true`, so this is genuinely broken). |
| `response.games[].playtime_forever` | `OwnedGame.playtime_minutes` | Absent → `0`. |
| `response.games[].rtime_last_played` | `OwnedGame.last_played_at` | Unix seconds; `0` or absent → `None`. |
| `response.games[].img_icon_url` | `OwnedGame.icon_url` | Composed into `https://media.steampowered.com/steamcommunity/public/images/apps/{appid}/{hash}.jpg`. Empty string or absent → `None`. |

### Invariant enforced post-parse

`OwnedGames.game_count` MUST equal `OwnedGames.games.len()`. Violation
→ `ErrorCategory::MalformedUpstream` (data-model.md §`OwnedGames`).

## Response — public profile, zero games

```json
{ "response": { "game_count": 0, "games": [] } }
```

Maps to a successful `OwnedGames` with `game_count: 0`,
`games: []`. NOT an error. (Spec Edge Case 1; FR-009 distinguishes
this from `ProfileNotAccessible`.)

## Response — private / restricted profile

```json
{ "response": {} }
```

Maps to `ErrorCategory::ProfileNotAccessible`. The decision rule is:
"the `response` object is empty OR is missing both `game_count` and
`games`" (research.md §2). The CLI exits with code `4`; the MCP layer
emits the `ProfileNotAccessible` error envelope.

## Non-2xx HTTP status mapping

| Status | Maps to |
|--------|---------|
| `200 OK` | parsed per above |
| `401`, `403` | `ErrorCategory::UpstreamFailure` (auth-themed message; key is not echoed) |
| `429 Too Many Requests` | `ErrorCategory::UpstreamRateLimit` |
| any other `4xx` | `ErrorCategory::UpstreamFailure` |
| any `5xx` | `ErrorCategory::UpstreamFailure` |

## Transport-layer failures

| Condition | Maps to |
|-----------|---------|
| DNS / TCP / TLS handshake failure | `ErrorCategory::NetworkFailure` |
| Request timeout (5 s) | `ErrorCategory::NetworkFailure` |
| Response body not valid JSON | `ErrorCategory::MalformedUpstream` |

## Fields explicitly NOT consumed

- `playtime_2weeks` — out of scope for FR-005.
- `playtime_windows_forever` / `playtime_mac_forever` / `playtime_linux_forever`
  — not required; FR-005 specifies *total* playtime only.
- `has_community_visible_stats` — orthogonal to library retrieval.

Leaving these unmapped keeps the wire→domain projection small and the
mock fixtures focused.

## Rate-limit note

Steam does not publish a documented per-key rate limit for
`GetOwnedGames`. The client makes a single request per tool
invocation (research.md §9) and does not retry on 429; the AI client
or the human operator decides whether to retry.
