# Phase 0 Research — Steam Games MCP Server

Resolves every NEEDS CLARIFICATION raised in plan.md *Technical Context*
plus the dependency / integration questions the feature surfaces.

## 1. Steam Web API — `GetOwnedGames` endpoint

- **Decision**: Call
  `https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/`
  via HTTPS GET with query parameters
  `?key=<STEAM_API_KEY>&steamid=<SteamID64>&include_appinfo=true&include_played_free_games=true&format=json`.
- **Rationale**:
  - This is the official, documented, key-only endpoint that returns a
    user's owned games with `appid`, `name`, `playtime_forever`,
    `img_icon_url`, `rtime_last_played`. All fields needed by FR-005
    (app ID, title, playtime) plus the optional fields the spec mentions
    (last played, icon).
  - `include_appinfo=true` is required, otherwise titles are not returned
    and we would not satisfy FR-005's "title" requirement.
  - `include_played_free_games=true` is needed because libraries are
    routinely a mix of owned-paid and played-free entries; omitting it
    would silently undercount, breaching FR-012.
  - No OAuth flow is required (assumptions section of spec).
- **Alternatives considered**:
  - `ISteamUser/GetPlayerSummaries`: returns profile-level info only,
    not the library. Rejected.
  - The Steamworks Web API auth flow: requires user OAuth via Steam
    Login. Out of scope per spec assumptions.
  - The community XML profile endpoint (`?xml=1`): undocumented, returns
    HTML on private profiles, no playtime, no stable schema. Rejected.

## 2. Distinguishing "private profile" from "empty library"

- **Decision**:
  - If the parsed response object's `response` field is empty (`{}`) or
    is missing both `game_count` and `games` → map to
    `ErrorCategory::ProfileNotAccessible`.
  - If `response.game_count == 0` and `response.games` is `[]` (or
    missing) → return success with an empty list of games (this is
    "user has zero owned games"), and surface the count to the caller.
- **Rationale**: This is the documented Steam behavior: private profiles
  return an empty `response: {}`, while public-profiles-with-zero-games
  return `response: { "game_count": 0, "games": [] }`. The spec
  explicitly requires this distinction (Edge Cases bullet 1; FR-009;
  assumptions final bullet).
- **Alternatives considered**:
  - Probing `GetPlayerSummaries` for `communityvisibilitystate` first to
    pre-detect private profiles: doubles the request count, adds
    latency, and is not necessary because the primary endpoint already
    signals the case unambiguously.

## 3. Steam identifier handling for MVP

- **Decision**: Accept only 17-digit SteamID64 for the MVP. Vanity URL
  resolution via `ISteamUser/ResolveVanityURL` is out of scope.
- **Rationale**: Matches the spec's assumptions section ("The target
  Steam user is identified by their SteamID64 in the primary flow.
  Vanity URL resolution may be supported as an extension but is not
  required for the MVP."). Keeps the request count at 1 per invocation
  (helps SC-001).
- **Alternatives considered**: Auto-detect vanity vs ID and resolve via
  a second call — rejected for MVP scope.

## 4. MCP Rust SDK — `rmcp`

- **Decision**: Depend on the official `rmcp` crate (the Rust SDK
  published under the `modelcontextprotocol` organisation). Use the
  stdio transport. Register a single tool `steam_games`.
- **Rationale**:
  - `rmcp` is the canonical Rust binding to the Model Context Protocol,
    maintained alongside the Python and TypeScript SDKs. Picking the
    official SDK matches FR-010's "installable into a standard
    MCP-compatible client".
  - Stdio is the universally supported transport for local MCP servers
    across Claude Code, Continue, GitHub Copilot, and other hosts. Spec
    explicitly targets local single-machine demo (assumptions section).
- **Alternatives considered**:
  - Implementing the JSON-RPC framing by hand: rejected — pure churn,
    no learning value relative to the spec, and risks subtle
    incompatibility with hosts.
  - Wrapping a Node/Python MCP SDK as the protocol adapter and shelling
    out to the Rust CLI: rejected — the variant explicitly accepts a
    pure-Rust MCP path and a pure-Rust path keeps the dependency
    surface smallest.
  - HTTP/SSE transport: not needed for the lab; stdio is the
    lowest-friction transport for the demo.

## 5. CLI argument library

- **Decision**: Use `clap` v4 with the derive feature.
- **Rationale**: De-facto standard, gives typed args, auto-generates
  `--help` (FR-002, US2 acceptance #3), supports the `--json` flag
  cleanly (FR-003), and integrates with `assert_cmd` for tests.
- **Alternatives considered**: `argh` (less ergonomic for sub-options),
  hand-rolled parsing (would not satisfy "all supported arguments
  documented" cheaply).

## 6. Error category mapping

- **Decision**: Define a single `ErrorCategory` enum in `steam-core`,
  one variant per FR-009 class:
  - `MissingCredentials` — env var unset/empty.
  - `InvalidIdentifier` — non-17-digit input.
  - `ProfileNotAccessible` — Steam returns `response: {}`.
  - `UpstreamRateLimit` — HTTP 429 from Steam.
  - `UpstreamFailure` — HTTP 5xx, or 4xx other than 429.
  - `NetworkFailure` — `reqwest::Error` with `is_timeout()` /
    `is_connect()` / `is_request()` true.
  - `MalformedUpstream` — JSON deserialisation error.
  - `SchemaValidation` — only ever produced by `steam-mcp` (raised by
    the MCP layer when input fails the tool's JSON Schema).
- **Rationale**: Maps 1:1 to FR-009 and is also what the AI client
  needs to format an actionable reply. Exit codes (CLI) and MCP error
  payloads (server) both derive from this single enum, so the two
  surfaces cannot drift.
- **Alternatives considered**: A single opaque "Steam call failed"
  string — rejected, fails FR-009.

## 7. Exit-code policy

- **Decision**: One exit code per `ErrorCategory`:
  - `0` — success.
  - `2` — `InvalidIdentifier` (bad input).
  - `3` — `MissingCredentials`.
  - `4` — `ProfileNotAccessible`.
  - `5` — `UpstreamRateLimit`.
  - `6` — `UpstreamFailure`.
  - `7` — `NetworkFailure`.
  - `8` — `MalformedUpstream`.
- **Rationale**: Distinct, scriptable, stable. SC-005 demands an exact
  match between failure and non-zero exit code; the table above is the
  authority. Codes 0–1 and 64+ are intentionally avoided (Unix
  convention: 0 success, 1 generic, 64+ reserved by `sysexits.h`).
- **Alternatives considered**: A single `1` for any failure —
  satisfies SC-005's success/failure parity but loses scripting value
  and discards information already available in `ErrorCategory`.

## 8. Logging and observability strategy

- **Decision**:
  - Use `tracing` + `tracing-subscriber` with the
    `EnvFilter` layer.
  - The MCP server emits a single `INFO`-level structured event per
    invocation with fields `steam_id`, `outcome`, `duration_ms`,
    `request_id`. This satisfies FR-008.
  - Logs go to **stderr only** — `stdout` is owned by the MCP stdio
    transport.
  - The `ApiKey` newtype implements `Debug`/`Display` to print
    `***` and never the underlying string; the key is also never
    included in any `tracing::field`, never interpolated into request
    URLs that are logged, and never copied into `SteamError`.
- **Rationale**: Constitution Principle V (config hygiene & observability)
  honored in spirit: explicit redaction at the type boundary makes it
  impossible to accidentally log the key from a downstream span; stderr
  isolation is mandatory for any stdio MCP server.
- **Alternatives considered**:
  - `log` + `env_logger`: less ergonomic for structured fields, harder
    to redact a key across spans. Rejected.
  - Writing logs to a file: complicates the demo and the README setup
    (FR-011).

## 9. Concurrency & rate-limit handling

- **Decision**: Single outbound request per tool invocation. No client-
  side retries on 429 in MVP — surface `UpstreamRateLimit` to the
  caller. Concurrent MCP invocations are allowed by the server (FR
  Edge Cases bullet 6); the underlying `reqwest::Client` is `Clone`
  and connection-pooled.
- **Rationale**: Avoids accidentally amplifying rate-limit pressure;
  the AI client (or the human at the terminal) is the right place to
  decide whether to retry. Keeps the per-call latency budget tight for
  SC-001.
- **Alternatives considered**: Exponential backoff on 429 — risks
  blowing SC-001's 5 s budget on the very call that's already
  throttled.

## 10. Testing strategy

- **Decision**:
  - `steam-core`: unit tests for `SteamId` parsing and `ErrorCategory`
    mapping. Integration tests under `crates/steam-core/tests/` use
    `wiremock` to stub each Steam response shape (happy path, 0-game
    public, private `response: {}`, 429, 500, malformed JSON,
    1000-game payload synthesised in-test for FR-012).
  - `steam-cli`: integration tests under `crates/steam-cli/tests/` use
    `assert_cmd` + `predicates` to assert exit codes per
    `ErrorCategory` (the SC-005 matrix), JSON output schema, and
    `--help` content.
  - `steam-mcp`: integration test that boots the server with the
    `rmcp` in-memory transport, sends a `tools/list` then a `tools/call`
    for `steam_games`, asserts the response shape and that
    schema-invalid input is rejected before any Steam call is made.
  - Live Steam is **never** called by automated tests.
- **Rationale**: Constitution Principle III (test discipline) honored
  with explicit suites per crate. Every error class is reachable in
  CI (SC-003 in spirit).
- **Alternatives considered**: A cassette/VCR-style recorded session
  against live Steam — rejected, key leakage risk and brittle to
  Steam-side library changes.

## 11. Repository tooling

- **Decision**: At the workspace root, add `rust-toolchain.toml`
  pinning the stable channel, plus a `Makefile.toml` (cargo-make) or
  plain `justfile` exposing the canonical commands `build`, `test`,
  `lint`, `run-cli`, `run-mcp` so the README quickstart can reference
  short commands and stay accurate (FR-011).
- **Rationale**: Reduces "second person follows README" friction
  (SC-004).
- **Alternatives considered**: Bare `cargo` commands only — workable
  but less discoverable for an MCP-client registration step that
  references an absolute binary path.

## 12. Open items deferred to /speckit-tasks

None — all NEEDS CLARIFICATION items from plan.md are resolved above.
The following are intentionally **not** treated as NEEDS CLARIFICATION
because the spec already pins them as out-of-scope: vanity URL
resolution (§3 above, also Spec Assumptions), remote/multi-tenant
hosting (Spec Assumptions), and pushing data back into Steam (Spec
Assumptions).
