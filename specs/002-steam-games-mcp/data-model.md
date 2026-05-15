# Phase 1 Data Model — Steam Games MCP Server

All entities defined here live in the `steam-core` crate so they can be
reused by both `steam-cli` and `steam-mcp` without either adapter
re-deriving them. The MCP layer additionally re-exports a `schemars`-
annotated request/response pair (§ MCP Tool Descriptor).

## Entity: `SteamId`

A wrapper around the 17-digit Steam community ID (SteamID64).

| Field | Type | Notes |
|-------|------|-------|
| `value` | `u64` | Always 17 decimal digits when displayed. |

**Validation rules**
- Constructed via `SteamId::parse(&str) -> Result<Self, ErrorCategory>`.
- Input MUST be a 17-character string of ASCII decimal digits.
- Numeric value MUST be `>= 76561197960265728` (Steam's documented
  lower bound for individual accounts: base value `0x0110000100000000`).
- Non-matching input → `ErrorCategory::InvalidIdentifier`.

**Display**: emits the canonical 17-digit string. No `Debug` derivation
that prints anything other than the decimal value; safe to log.

## Entity: `ApiCredential`

Wrapper around the Steam Web API key.

| Field | Type | Notes |
|-------|------|-------|
| `key` | `String` (private) | Backing store; never exposed. |

**Validation rules**
- Constructed via `ApiCredential::from_env(var: &str) -> Result<Self, ErrorCategory>`.
- Variable MUST be set and non-empty after trimming whitespace.
- Otherwise → `ErrorCategory::MissingCredentials`.

**Confidentiality contract**
- `Debug` and `Display` impls emit `***` only.
- The key is consumed by an internal `as_query_param()` accessor that
  is only called inside the HTTP layer; callers cannot retrieve the
  raw value.
- The key MUST NOT be stored inside any `SteamError` variant, any
  `tracing` field, or any panic message.

## Entity: `OwnedGame`

A single entry in a Steam user's library.

| Field | Type | Required | Notes |
|-------|------|:--------:|-------|
| `app_id` | `u32` | yes | Steam application ID. (FR-005) |
| `name` | `String` | yes | Game title. Only present if the upstream call was made with `include_appinfo=true`. (FR-005) |
| `playtime_minutes` | `u32` | yes | `playtime_forever` from Steam; minutes. (FR-005) |
| `last_played_at` | `Option<DateTime<Utc>>` | no | Parsed from `rtime_last_played` (unix seconds); `None` when Steam reports `0` or omits the field. |
| `icon_url` | `Option<String>` | no | Constructed from `img_icon_url` if present; spec calls this out as optional. |

**Validation rules**
- `app_id` and `name` MUST be present after deserialisation; missing
  either → `ErrorCategory::MalformedUpstream`.
- `playtime_forever` field is optional in the wire format; absent →
  treated as `0` (Steam omits it for never-played games).
- `name` is truncated to 256 chars defensively (Steam titles are well
  under this; protects MCP payloads).

## Entity: `OwnedGames`

The result of one successful query.

| Field | Type | Notes |
|-------|------|-------|
| `steam_id` | `SteamId` | Echoed back for traceability. |
| `game_count` | `u32` | Count reported by Steam. Always equals `games.len()` after parsing; mismatch → `ErrorCategory::MalformedUpstream`. |
| `games` | `Vec<OwnedGame>` | May be empty (zero-owned-games case, distinct from `ProfileNotAccessible`). |
| `fetched_at` | `DateTime<Utc>` | Set by the client immediately before the request returns; aids the demo (SC-002) by proving freshness. |

**Invariants**
- `game_count == games.len()` after construction (guaranteed by parser).
- Bounded only by the Steam library size; FR-012 explicitly allows
  1000+ entries, and the parser does not truncate.

## Entity: `ErrorCategory`

The single source of truth for failure mapping. Both adapters derive
their exit codes / MCP error payloads from it.

| Variant | When | CLI exit code | MCP error message theme |
|---------|------|:-------------:|-------------------------|
| `MissingCredentials` | `STEAM_API_KEY` unset / empty. (FR-007, FR-009) | `3` | "Steam API key not configured" |
| `InvalidIdentifier` | `SteamId::parse` rejected the input. (FR-009) | `2` | "Steam ID must be a 17-digit number" |
| `ProfileNotAccessible` | Steam returned `response: {}`. (FR-009, Edge Case 1) | `4` | "Profile is private or otherwise inaccessible" |
| `UpstreamRateLimit` | Steam returned HTTP 429. (FR-009) | `5` | "Steam rate-limited the request" |
| `UpstreamFailure` | Steam returned any other non-2xx. (FR-009) | `6` | "Steam upstream returned an error" |
| `NetworkFailure` | `reqwest` failed before getting a response. (FR-009) | `7` | "Network failure contacting Steam" |
| `MalformedUpstream` | Response body did not parse or violated invariants. (FR-009, Edge Case 4) | `8` | "Steam returned a malformed response" |
| `SchemaValidation` | (`steam-mcp` only) tool arguments did not match the input schema. (FR-006) | n/a | "Tool arguments did not match the declared schema" |

**Contract**
- Every variant is reachable in CI by an integration test
  (Constitution Principle III).
- The textual error message does not contain the API key, the raw
  response body, or any header value (Constitution Principle V).
- `SchemaValidation` exists only on the MCP side; the CLI cannot
  reach it because `clap` rejects malformed input before the
  business path is entered.

## Entity: `ToolInvocationRecord`

Server-side log entry produced once per MCP tool call. Not a wire
type — it exists only as `tracing` event fields.

| Field | Type | Notes |
|-------|------|-------|
| `request_id` | `Uuid` (v4) | Generated per call by `steam-mcp`. |
| `tool_name` | `&'static str` | Always `"steam_games"` for this feature. |
| `steam_id` | `String` | The arg the AI client sent; logged verbatim so the demo can prove non-hallucination. (FR-008) |
| `outcome` | `&'static str` | `"ok"` or the `ErrorCategory` variant name. |
| `duration_ms` | `u64` | Wall-clock between tool dispatch and reply. |
| `started_at` | `DateTime<Utc>` | Emitted in RFC 3339. |

**Invariants**
- Emitted exactly once per call, regardless of outcome. The MCP
  server wraps every tool dispatch in a `tracing::info_span!` whose
  closing event carries these fields.
- The API key field is absent by construction (the field set is the
  closed list above).

## MCP Tool Descriptor

The protocol-level declaration the AI client sees (Spec Key Entity
"MCP Tool Descriptor"). The on-wire shape is documented in
`contracts/mcp-tool-schema.json`; the Rust source-of-truth is two
structs in `crates/steam-mcp/src/tool.rs` annotated with `schemars`.

### `SteamGamesArgs` (input)

| Field | Type | Required | Validation |
|-------|------|:--------:|------------|
| `steam_id` | string | yes | 17-digit numeric string, regex `^[0-9]{17}$` |
| `format` | string enum (`"json"`, `"summary"`) | no, default `"json"` | Echoes the human-vs-structured split also offered by the CLI. |

### `SteamGamesResult` (output)

| Field | Type | Notes |
|-------|------|-------|
| `steam_id` | string | The 17-digit input echoed back. |
| `game_count` | integer (`u32`) | Same as `games.len()`. |
| `games` | array of game objects | Each object: `app_id` (integer), `name` (string), `playtime_minutes` (integer), `last_played_at` (string, RFC 3339, nullable), `icon_url` (string, nullable). |
| `fetched_at` | string | RFC 3339 timestamp set when Steam responded. |

### Error envelope (MCP)

On failure the tool returns an MCP error result whose `content` is a
single text item containing JSON of the shape:

```json
{ "error": { "category": "ProfileNotAccessible", "message": "Profile is private or otherwise inaccessible" } }
```

`category` is one of the eight `ErrorCategory` discriminants above.
The MCP layer never returns a raw 500-style protocol error for these
known cases — they are explicit, named, machine-readable outcomes
(FR-009).
