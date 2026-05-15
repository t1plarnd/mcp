---

description: "Task list for Steam Games MCP Server (feature 002-steam-games-mcp)"
---

# Tasks: Steam Games MCP Server

**Input**: Design documents from `/specs/002-steam-games-mcp/`
**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: INCLUDED. Plan.md mandates tests under Constitution Principle III (cargo test per crate, wiremock-stubbed Steam, assert_cmd for CLI, in-process MCP roundtrip).

**Organization**: Tasks are grouped by user story (US1 = MCP tool, US2 = standalone CLI, US3 = error coverage) to enable independent implementation and testing.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Different file, no incomplete-task dependency — safe to parallelize.
- **[Story]**: US1 | US2 | US3 (omitted for Setup, Foundational, Polish).
- File paths are absolute within the repository root (`/home/dysha/project/mcp`).

## Path Conventions

Cargo workspace at repo root. Three crates under `crates/`:

- `crates/steam-core/` — domain library.
- `crates/steam-cli/`  — standalone CLI binary (US2).
- `crates/steam-mcp/`  — MCP protocol adapter binary (US1).

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Initialize the Cargo workspace, the three crate skeletons, and repo tooling.

- [X] T001 Create workspace root `Cargo.toml` listing members `crates/steam-core`, `crates/steam-cli`, `crates/steam-mcp` and a `[workspace.package]` block (rust-version = "1.75", edition = "2021"); add empty `crates/` directory.
- [X] T002 Scaffold `crates/steam-core` library crate: `crates/steam-core/Cargo.toml` (deps: `reqwest` with `rustls-tls` + `json`, `serde`, `serde_json`, `tokio` macros+rt-multi-thread, `thiserror`, `tracing`, `url`, `chrono` with `serde`, `uuid` v4) and stub `crates/steam-core/src/lib.rs`.
- [X] T003 Scaffold `crates/steam-cli` binary crate: `crates/steam-cli/Cargo.toml` (deps: `steam-core` path, `clap` v4 with `derive`, `tokio` rt, `tracing-subscriber` with `env-filter`, `serde_json`, `anyhow` for top-level handler only) and stub `crates/steam-cli/src/main.rs`.
- [X] T004 Scaffold `crates/steam-mcp` binary crate: `crates/steam-mcp/Cargo.toml` (deps: `steam-core` path, `rmcp` stdio feature, `schemars`, `tokio` rt, `tracing`, `tracing-subscriber` env-filter, `serde`, `serde_json`, `uuid`) and stub `crates/steam-mcp/src/main.rs`.
- [X] T005 [P] Add `rust-toolchain.toml` at repo root pinning `channel = "stable"` and `components = ["rustfmt", "clippy"]`.
- [X] T006 [P] Add `.gitignore` entries for `target/`, `.env`, `.envrc` at repo root (extend existing if present).
- [X] T007 [P] Add `rustfmt.toml` at repo root (edition = "2021", max_width = 100) and `clippy.toml` (msrv = "1.75").
- [X] T008 [P] Add a `justfile` at repo root with recipes `build`, `test`, `lint` (`cargo clippy --all-targets --all-features -- -D warnings`), `fmt`, `run-cli`, `run-mcp` (FR-011, SC-004 friction reduction).

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Build the `steam-core` domain library plus its happy-path Steam HTTP client. Both adapters (US1 and US2) link this crate.

**CRITICAL**: No US1 or US2 task may begin until Phase 2 is complete.

- [X] T009 [P] Implement `ErrorCategory` enum + `SteamError` (thiserror) in `crates/steam-core/src/error.rs` with all eight variants from data-model.md (`MissingCredentials`, `InvalidIdentifier`, `ProfileNotAccessible`, `UpstreamRateLimit`, `UpstreamFailure`, `NetworkFailure`, `MalformedUpstream`, `SchemaValidation`). No variant stores response bodies or header values.
- [X] T010 [P] Implement `SteamId` newtype in `crates/steam-core/src/model.rs` with `parse(&str) -> Result<Self, ErrorCategory>`, the 17-digit regex check, the `>= 76561197960265728` lower-bound check, and a non-leaking `Display` impl emitting the canonical decimal string.
- [X] T011 [P] Implement `ApiCredential` in `crates/steam-core/src/api_key.rs`: private `key: String`, `from_env(var: &str) -> Result<Self, ErrorCategory>` returning `MissingCredentials` on unset/empty/whitespace-only, manual `Debug`/`Display` printing only `***`, internal `as_query_param() -> &str` accessor (crate-private).
- [X] T012 [P] Implement `OwnedGame`, `OwnedGames` structs in `crates/steam-core/src/model.rs` (fields per data-model.md), with `serde` `Deserialize` for the on-wire Steam shape (mapping `playtime_forever` → `playtime_minutes`, `rtime_last_played` → `Option<DateTime<Utc>>`, `img_icon_url` → `Option<String>` constructed against the Steam CDN URL template) and a custom deserializer that enforces `game_count == games.len()` (otherwise → `MalformedUpstream`).
- [X] T013 Implement `SteamClient` in `crates/steam-core/src/client.rs` (depends on T009–T012): owns a `reqwest::Client`, exposes `async fn get_owned_games(&self, key: &ApiCredential, id: &SteamId) -> Result<OwnedGames, SteamError>`. Builds the URL `https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/` with query params `key`, `steamid`, `include_appinfo=true`, `include_played_free_games=true`, `format=json`. Configurable base URL via constructor for test injection. 5 s default timeout (overridable via `STEAM_HTTP_TIMEOUT_MS` env var, per quickstart.md §Troubleshooting). The API key is appended only at URL build time and never logged.
- [X] T014 Map HTTP outcomes to `ErrorCategory` inside `crates/steam-core/src/client.rs` (depends on T013): empty `response: {}` → `ProfileNotAccessible`; HTTP 429 → `UpstreamRateLimit`; other non-2xx → `UpstreamFailure`; `reqwest::Error::is_timeout()`/`is_connect()`/`is_request()` → `NetworkFailure`; JSON decode failure or invariant violation → `MalformedUpstream`.
- [X] T015 Wire public exports in `crates/steam-core/src/lib.rs`: re-export `ApiCredential`, `SteamId`, `OwnedGame`, `OwnedGames`, `SteamClient`, `SteamError`, `ErrorCategory`. Keep `as_query_param` crate-private.
- [X] T016 [P] Unit tests for `SteamId::parse` in `crates/steam-core/src/model.rs` (mod tests): 17-digit accepts, 16-digit rejects, 18-digit rejects, leading whitespace rejects, non-ASCII digit rejects, value below `76561197960265728` rejects.
- [X] T017 [P] Unit tests for `ApiCredential::from_env` in `crates/steam-core/src/api_key.rs` (mod tests, use a unique env var name per test to avoid races): unset → `MissingCredentials`, empty → `MissingCredentials`, whitespace-only → `MissingCredentials`, set → ok; assert `format!("{:?}", cred)` and `format!("{}", cred)` both equal `"***"`.
- [X] T018 [P] Unit test for `OwnedGames` deserializer in `crates/steam-core/src/model.rs` enforcing `game_count == games.len()` mismatch → `MalformedUpstream`.
- [X] T019 Happy-path wiremock integration test in `crates/steam-core/tests/client_integration.rs`: stub the Steam endpoint with a 3-game public-profile response, call `SteamClient::get_owned_games`, assert all fields decoded incl. `playtime_minutes`, `last_played_at` (rtime → RFC 3339), `icon_url`.

**Checkpoint**: `steam-core` builds, all unit + happy-path integration tests pass. US1 and US2 may now proceed in parallel.

---

## Phase 3: User Story 1 - AI client retrieves user's Steam game library via MCP (Priority: P1) 🎯 MVP

**Goal**: Expose a registered `steam_games` MCP tool over stdio. Tool input schema validates a 17-digit `steam_id` and optional `format`; tool delegates to `steam-core`; success returns structured `SteamGamesResult` matching `contracts/mcp-tool-schema.json`.

**Independent Test**: Boot `steam-mcp` over the `rmcp` in-memory transport, send `tools/list` then `tools/call` for `steam_games` with a wiremock-stubbed Steam upstream; assert the response payload matches `SteamGamesResult` and the stderr log contains one structured invocation event with `outcome=ok`.

### Tests for User Story 1

> Write before implementation; expected to FAIL until US1 tasks land.

- [X] T020 [P] [US1] Integration test in `crates/steam-mcp/tests/tool.rs`: list registered tools, assert `steam_games` is present with `inputSchema` matching `contracts/mcp-tool-schema.json` `SteamGamesArgs` (required `steam_id`, optional `format` enum, `additionalProperties: false`).
- [X] T021 [P] [US1] Integration test in `crates/steam-mcp/tests/tool.rs`: call `steam_games` against a wiremock-stubbed 3-game library; assert response shape matches `SteamGamesResult` (steam_id echo, game_count == games.length, fetched_at RFC 3339).
- [X] T022 [P] [US1] 1000-game payload test in `crates/steam-mcp/tests/tool.rs` (FR-012, SC-001): wiremock returns a synthesised 1000-entry response; assert `game_count == 1000`, no truncation, no entry lost.
- [X] T023 [P] [US1] Tracing assertion test in `crates/steam-mcp/tests/tool.rs`: install a `tracing_subscriber` test layer capturing fields; after a successful call assert exactly one info event with fields `request_id`, `tool_name="steam_games"`, `steam_id`, `outcome="ok"`, `duration_ms`, `started_at`; assert no field named `key`/`api_key`/`STEAM_API_KEY` is present anywhere (FR-008, Constitution V).

### Implementation for User Story 1

- [X] T024 [P] [US1] Define `SteamGamesArgs` and `SteamGamesResult` request/response structs in `crates/steam-mcp/src/tool.rs`, both deriving `serde::{Serialize, Deserialize}` and `schemars::JsonSchema`. Mirror data-model.md field-for-field; `steam_id` field annotated with `#[schemars(regex(pattern = "^[0-9]{17}$"))]`; `format` enum `{Json, Summary}` with `#[serde(rename_all = "lowercase")]` and default `Json`; `additionalProperties = false` enforced via `#[serde(deny_unknown_fields)]` + schema attribute.
- [X] T025 [P] [US1] Define the MCP error envelope serializer in `crates/steam-mcp/src/tool.rs`: a small `fn error_envelope(category: ErrorCategory, message: &str) -> serde_json::Value` returning `{ "error": { "category": "...", "message": "..." } }`. Variant names spelled exactly as in the `ErrorEnvelope` enum in `contracts/mcp-tool-schema.json`.
- [X] T026 [US1] Implement the `steam_games` tool handler in `crates/steam-mcp/src/tool.rs` (depends on T024, T025): on entry, parse `steam_id` into `SteamId` (validation already done by JSON Schema, but call `SteamId::parse` as defense-in-depth); construct `SteamClient` and `ApiCredential::from_env("STEAM_API_KEY")`; call `get_owned_games`; on `Ok` map to `SteamGamesResult`; on `Err(SteamError)` map to MCP error result whose content is one text item containing `error_envelope(...)` JSON. Never return a raw protocol error for any known `ErrorCategory`.
- [X] T027 [US1] Implement tool registry in `crates/steam-mcp/src/server.rs`: register `steam_games` with name + description constants matching `contracts/mcp-tool-schema.json` exactly (`name: "steam_games"`, `description: "Retrieve the list of games owned by a Steam user, sourced live from the Steam Web API. Returns app id, title, total playtime, and (when available) last-played timestamp and icon URL."`). Schema generated from the `schemars` derives on `SteamGamesArgs` / `SteamGamesResult`.
- [X] T028 [US1] Implement structured-logging bootstrap in `crates/steam-mcp/src/logging.rs`: `tracing-subscriber` with `EnvFilter::from_default_env().add_directive("info".parse()?)` writing to **stderr only** (`with_writer(std::io::stderr)`). Provide an `instrument_call` helper that wraps the handler future in an `info_span!("steam_games_call", request_id=%uuid_v4, tool_name="steam_games", steam_id=%steam_id_str)` and emits the closing event with `outcome`, `duration_ms`, `started_at` fields. Helper must guarantee the event fires on every code path incl. errors.
- [X] T029 [US1] Implement `crates/steam-mcp/src/main.rs`: `#[tokio::main]` async entry that calls `logging::init()`, builds the `rmcp` stdio server, attaches the tool registry from `server.rs`, and serves until stdin closes. No `println!`/`eprintln!` outside `tracing`; `stdout` is owned by the rmcp transport.

**Checkpoint**: A compliant MCP client can register `steam-mcp`, list tools, call `steam_games`, and receive a typed result. All US1 tests pass.

---

## Phase 4: User Story 2 - Direct CLI usage from terminal (Priority: P2)

**Goal**: `steam-cli <STEAM_ID> [--format json|human] [--verbose]` produces a documented list of owned games on stdout and exits 0 on success.

**Independent Test**: With `STEAM_API_KEY` set (real or test-stubbed) and a wiremock-redirected client base URL, run the compiled `steam-cli` binary against a 3-game stub; assert exit code 0, expected human header on stdout, and that `--format json` produces a document validating against `SteamGamesResult`.

### Tests for User Story 2

- [X] T030 [P] [US2] `assert_cmd` test in `crates/steam-cli/tests/cli.rs`: `--help` output contains required positional `STEAM_ID`, the `--format` flag with `json|human` values, `--verbose`, `--version`, and lists `STEAM_API_KEY` as a required environment variable (US2 acceptance #3, FR-011).
- [X] T031 [P] [US2] `assert_cmd` test in `crates/steam-cli/tests/cli.rs` with wiremock + `STEAM_API_BASE_URL` test override: happy path for a 3-game library prints `Games owned by <ID>: 3\n\n` followed by 3 tab-separated lines `<APP_ID>\t<NAME>\t<HOURS> h`. Exit code 0.
- [X] T032 [P] [US2] `assert_cmd` test in `crates/steam-cli/tests/cli.rs`: same stub with `--format json`; `serde_json::from_slice` the stdout and assert it conforms to `SteamGamesResult` (presence of `steam_id`, `game_count` == 3, `games.len()` == 3, `fetched_at` parses as RFC 3339). Exit code 0.

### Implementation for User Story 2

- [X] T033 [P] [US2] Implement `clap` derive `Args` struct in `crates/steam-cli/src/args.rs`: positional `steam_id: String`, `#[arg(long, value_enum, default_value_t = Format::Human)] format`, `#[arg(long)] verbose: bool`. Enum `Format { Human, Json }`. Built-in `--help`/`--version` are clap default behavior. Document `STEAM_API_KEY` in the `#[command(long_about = ...)]` block.
- [X] T034 [P] [US2] Implement formatters in `crates/steam-cli/src/output.rs`: `fn write_human(w: &mut dyn Write, games: &OwnedGames) -> io::Result<()>` emitting the `Games owned by <ID>: <COUNT>\n\n<APP_ID>\t<NAME>\t<HOURS> h\n` shape per `contracts/cli-contract.md`; `fn write_json(w: &mut dyn Write, games: &OwnedGames) -> io::Result<()>` emitting `serde_json::to_writer` of a struct shaped exactly like `SteamGamesResult` from the MCP contract (so MCP and CLI JSON stay byte-compatible). `PLAYTIME_HOURS = playtime_minutes / 60` integer-truncated.
- [X] T035 [P] [US2] Implement `crates/steam-cli/src/exit.rs`: `fn exit_code(cat: ErrorCategory) -> i32` returning the exact mapping from `contracts/cli-contract.md` (`InvalidIdentifier`→2, `MissingCredentials`→3, `ProfileNotAccessible`→4, `UpstreamRateLimit`→5, `UpstreamFailure`→6, `NetworkFailure`→7, `MalformedUpstream`→8). `SchemaValidation` is unreachable from CLI — call `unreachable!()` for compile-time clarity.
- [X] T036 [US2] Implement `crates/steam-cli/src/main.rs` (depends on T033–T035): `#[tokio::main]` async entry; install `tracing-subscriber` to stderr (level INFO by default, DEBUG with `--verbose`, `RUST_LOG` overrides both); parse args; build `ApiCredential::from_env("STEAM_API_KEY")` and `SteamClient`; parse `SteamId`; call `get_owned_games`; on `Ok` dispatch to chosen formatter on stdout; on `Err(SteamError)` write `error: <kebab-category>: <message>\n` to stderr and `process::exit(exit_code(cat))`. Top-level panic handler exits 1.

**Checkpoint**: Both `steam-cli` (US2) and `steam-mcp` (US1) work end-to-end on the happy path against a wiremock-stubbed Steam.

---

## Phase 5: User Story 3 - Graceful handling of error conditions (Priority: P3)

**Goal**: Every `ErrorCategory` from FR-009 is reachable via both adapters and produces a distinguishable, non-crashing, key-redacting outcome. CLI exit-code matrix matches `contracts/cli-contract.md`; MCP error envelope matches `contracts/mcp-tool-schema.json` `ErrorEnvelope`.

**Independent Test**: Drive each error class through both adapters under wiremock; assert CLI exit codes and MCP envelopes per the contracts. Confirm the Steam API key never appears in any stdout, stderr, or tracing field.

### Tests for User Story 3

- [X] T037 [P] [US3] wiremock test in `crates/steam-core/tests/client_integration.rs`: stubbed `response: {}` → `Err(SteamError)` with `category == ProfileNotAccessible` (distinct from a 0-game public profile which must succeed).
- [X] T038 [P] [US3] wiremock test in `crates/steam-core/tests/client_integration.rs`: stubbed HTTP 429 → `UpstreamRateLimit`.
- [X] T039 [P] [US3] wiremock test in `crates/steam-core/tests/client_integration.rs`: stubbed HTTP 500 → `UpstreamFailure`; stubbed HTTP 401 → `UpstreamFailure`.
- [X] T040 [P] [US3] wiremock test in `crates/steam-core/tests/client_integration.rs`: stubbed body `{"response": {"game_count": 2, "games": [{...one game...}]}}` → `MalformedUpstream` (game_count mismatch).
- [X] T041 [P] [US3] wiremock test in `crates/steam-core/tests/client_integration.rs`: stubbed body `not json at all` → `MalformedUpstream`.
- [X] T042 [P] [US3] wiremock test in `crates/steam-core/tests/client_integration.rs`: server refuses connection (use an unreachable port via `SteamClient` constructor) → `NetworkFailure`.
- [X] T043 [P] [US3] wiremock test in `crates/steam-core/tests/client_integration.rs`: 0-game public profile `{"response": {"game_count": 0, "games": []}}` → `Ok(OwnedGames)` with empty `games` (distinct success from `ProfileNotAccessible`).
- [X] T044 [P] [US3] `assert_cmd` exit-code matrix test in `crates/steam-cli/tests/cli.rs`: drive each of the seven CLI-reachable categories (Invalid, Missing, NotAccessible, RateLimit, UpstreamFailure, NetworkFailure, Malformed) and assert exit codes 2,3,4,5,6,7,8 respectively, plus the kebab-case `error: <category>: <message>` line on stderr.
- [X] T045 [P] [US3] `assert_cmd` API-key-redaction test in `crates/steam-cli/tests/cli.rs`: set `STEAM_API_KEY=ABC123DEADBEEF`, force an `UpstreamFailure` via wiremock 500, assert the literal string `ABC123DEADBEEF` does not appear in stdout or stderr of the process.
- [X] T046 [P] [US3] MCP schema-rejection test in `crates/steam-mcp/tests/tool.rs`: send `tools/call` with `steam_id` of 16 digits → MCP returns an error result whose envelope carries `category: "SchemaValidation"`; the wiremock Steam endpoint was NOT hit (assert 0 received requests).
- [X] T047 [P] [US3] MCP unknown-args rejection test in `crates/steam-mcp/tests/tool.rs`: send `tools/call` with `{ "steam_id": "...valid17...", "extra": true }` → `SchemaValidation`, Steam endpoint NOT hit (Edge Case "MCP client sends extra or unknown arguments").
- [X] T048 [P] [US3] MCP error envelope coverage test in `crates/steam-mcp/tests/tool.rs`: for each of {MissingCredentials, ProfileNotAccessible, UpstreamRateLimit, UpstreamFailure, NetworkFailure, MalformedUpstream}, force the upstream condition via wiremock and assert the returned MCP error result's text content is JSON validating against the `ErrorEnvelope` schema in `contracts/mcp-tool-schema.json` with the expected `category`.

### Implementation for User Story 3

- [X] T049 [US3] In `crates/steam-core/src/client.rs`, refine response classification (depends on Phase 2): distinguish `response: {}` from `response: { "game_count": 0, "games": [] }` in the deserializer — represent the wire type with a tagged `enum SteamResponse { Empty {}, Populated { game_count, games } }` (or equivalent serde flatten + check) so that `Empty` maps to `ProfileNotAccessible` and `Populated` with zero games maps to `Ok` (per research.md §2).
- [X] T050 [US3] In `crates/steam-core/src/client.rs`, ensure `reqwest::Error` matching covers all `NetworkFailure` cases (`is_timeout`, `is_connect`, `is_request`, `is_body`) and that *no* `reqwest::Error::to_string()` value is propagated into `SteamError` (avoid header/URL leakage). Use category-only messages from data-model.md.
- [X] T051 [US3] In `crates/steam-mcp/src/tool.rs`, wire schema-validation failures into the `SchemaValidation` envelope: catch JSON Schema rejection at the rmcp boundary (handler entry decodes `serde_json::Value` first, runs validation, then deserializes to `SteamGamesArgs`); any decode/validation failure returns `error_envelope(ErrorCategory::SchemaValidation, "Tool arguments did not match the declared schema")` and MUST NOT proceed to `steam-core` (FR-006). No outbound Steam call.
- [X] T052 [US3] In `crates/steam-cli/src/main.rs`, ensure the human stderr line format `error: <kebab-category>: <message>` (matching `cli-contract.md` Stderr contract) and that the message string is sourced from `ErrorCategory`'s display impl, never from raw upstream bytes or `reqwest` error strings.
- [X] T053 [US3] In `crates/steam-mcp/src/logging.rs`, on error paths set `outcome=<ErrorCategory variant name>` in the closing span event (consumed by T023 / T048). Confirm no log macro interpolates `ApiCredential` or the raw `STEAM_API_KEY` value.

**Checkpoint**: Every FR-009 error category is reachable, distinguishable, redacting, and covered by an automated test in CI. SC-003 and SC-005 satisfied.

---

## Phase 6: Polish & Cross-Cutting Concerns

- [X] T054 [P] Write `README.md` at repo root covering: prerequisites, build, `STEAM_API_KEY` setup, CLI smoke test, MCP client registration snippet for Claude Code / Claude Desktop / Continue / Copilot, error-class exit code table, troubleshooting (FR-010, FR-011, SC-004). Pull content from `specs/002-steam-games-mcp/quickstart.md` and keep both in sync.
- [X] T055 [P] Regenerate `contracts/mcp-tool-schema.json` from `schemars` output and confirm byte-equivalence with the committed contract (or update the contract in the same commit). Add a `cargo run -p steam-mcp -- --print-schema` debug subcommand or a doc-test that writes the schema for diff verification. *(Implementation: committed contract is kept authoritative — richer than `schemars`-derived output and adds `ErrorEnvelope`. `steam-mcp --print-schema` plus the `schema_descriptor_tests::descriptor_matches_committed_contract_shape` unit test in `steam-mcp/src/lib.rs` guard the load-bearing fields against drift.)*
- [X] T056 [P] Cross-check `contracts/cli-contract.md` flag list, exit codes, and stderr format against the implemented binary; update either side until they agree. Source of truth on disagreement is `data-model.md` `ErrorCategory`. *(Added `STEAM_HTTP_TIMEOUT_MS` and `STEAM_API_BASE_URL` rows to the env-vars table to match `--help`. Flags / exit codes / stderr line already aligned.)*
- [X] T057 [P] Run `cargo clippy --workspace --all-targets --all-features -- -D warnings`; fix all warnings. *(Allowed `clippy::unwrap_used` / `clippy::expect_used` in the new `schema_descriptor_tests` module, consistent with existing test modules.)*
- [X] T058 [P] Run `cargo fmt --all --check`; format any drift.
- [ ] T059 Manually execute `specs/002-steam-games-mcp/quickstart.md` §1–§7 end-to-end against a real Steam account; record any deviations as follow-up tasks. *(Agent-side: verified §1 release build, §4 reachability for `MissingCredentials` (exit 3) and `InvalidIdentifier` (exit 2), and `steam-mcp --print-schema`. §2/§3/§5/§6/§7 require a real `STEAM_API_KEY`, a live Steam profile, and an MCP-capable AI client; left for the operator to execute and record deviations.)*

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies — can start immediately.
- **Foundational (Phase 2)**: Depends on Setup. BLOCKS US1 and US2.
- **US1 (Phase 3)**: Depends on Foundational only.
- **US2 (Phase 4)**: Depends on Foundational only. Independent of US1.
- **US3 (Phase 5)**: Depends on Foundational; T044/T045 also depend on US2; T046–T048 also depend on US1.
- **Polish (Phase 6)**: Depends on all desired user stories being complete.

### User Story Dependencies

- **US1 (P1)** and **US2 (P2)** share `steam-core` but neither links the other — fully independent after Phase 2.
- **US3 (P3)** extends the error paths exercised by US1 and US2; the implementation tasks (T049–T053) require US1/US2 main flows to exist, but the wiremock core tests (T037–T043) depend only on Phase 2.

### Within Each User Story

- Tests are written first; assert they fail before implementation lands (Constitution III).
- For US1: schemars-derived types → tool handler → registry → main bootstrap.
- For US2: args → formatters → exit-code map → main wiring.
- For US3: steam-core classification refinements → adapter error surfacing → MCP schema-validation gate.

### Parallel Opportunities

- All Phase 1 `[P]` tasks (T005–T008) run in parallel after T001 lands.
- All Phase 2 model/error/credential tasks (T009–T012) run in parallel; T013–T015 then serialize on top.
- All Phase 2 unit tests (T016–T018) run in parallel.
- All US1 tests (T020–T023) run in parallel; impl pairs (T024, T025) run in parallel.
- All US2 tests (T030–T032) run in parallel; impl pairs (T033–T035) run in parallel.
- All US3 wiremock tests (T037–T043) run in parallel; all US3 adapter tests (T044–T048) run in parallel.
- Polish tasks (T054–T058) all parallelizable.

---

## Parallel Example: User Story 1

```bash
# Spawn the four US1 test tasks together (different test fns, same file ok if added in distinct commits, or split across files):
Task: "MCP tools/list assertion test (T020)"
Task: "MCP tools/call happy-path test (T021)"
Task: "MCP 1000-game payload test (T022)"
Task: "MCP tracing-event assertion test (T023)"

# Spawn the two US1 schema/struct tasks together (same file but disjoint regions if split, or split into tool.rs + envelope.rs):
Task: "schemars-derived request/response structs (T024)"
Task: "error envelope serializer (T025)"
```

## Parallel Example: Phase 2 Foundational

```bash
Task: "ErrorCategory + SteamError in crates/steam-core/src/error.rs (T009)"
Task: "SteamId newtype in crates/steam-core/src/model.rs (T010)"
Task: "ApiCredential in crates/steam-core/src/api_key.rs (T011)"
Task: "OwnedGame/OwnedGames in crates/steam-core/src/model.rs (T012)"
```

---

## Implementation Strategy

### MVP First (User Story 1 only)

1. Phase 1 Setup — workspace + tooling.
2. Phase 2 Foundational — `steam-core` happy path against wiremock.
3. Phase 3 US1 — `steam-mcp` registers `steam_games`, AI client can fetch a real library.
4. **STOP and VALIDATE** — run quickstart.md §1, §2, §5, §6 against a real Steam account.
5. Demo.

### Incremental Delivery

1. Phase 1 + Phase 2 → foundation green.
2. Add US1 → MVP demo against real Steam.
3. Add US2 → standalone CLI demonstrated (variant's "applied logic before adapter" requirement satisfied retroactively).
4. Add US3 → every error class reachable in CI; quickstart §4 and §7 run cleanly.
5. Polish → README, contract drift fixes, lint/fmt clean.

### Parallel Team Strategy

Two developers post-Phase-2:

- Dev A: US1 (Phase 3, all tasks).
- Dev B: US2 (Phase 4, all tasks).
- After both land: either dev picks up US3 tasks (they touch both adapters but each task is bounded).

---

## Notes

- [P] tasks touch disjoint files OR disjoint sections of a file with no incomplete predecessor.
- Every `ErrorCategory` variant is exercised by at least one automated test (Constitution III, SC-003).
- The Steam API key is never logged, never stored in `SteamError`, never printed by CLI stderr, never appears in any MCP tracing field. T023 and T045 enforce this in CI.
- `stdout` is owned by the MCP stdio protocol in `steam-mcp`; all server logs go to stderr (T028, FR-008).
- Wiremock substitutes the live Steam API in all automated tests; `cargo test` MUST NOT make outbound HTTPS calls (research.md §10).
- Commit cadence: one commit per task or per logical pair of (test, impl) within a single user story.
