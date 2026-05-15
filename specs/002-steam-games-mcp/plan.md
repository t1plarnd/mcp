# Implementation Plan: Steam Games MCP Server

**Branch**: `002-steam-games-mcp` | **Date**: 2026-05-16 | **Spec**: [spec.md](./spec.md)
**Input**: Feature specification from `/specs/002-steam-games-mcp/spec.md`

## Summary

Deliver a Rust workspace with two binaries — a standalone `steam-cli` and an
MCP-protocol server `steam-mcp` — that share a single `steam-core` library
encapsulating the Steam Web API client and domain types. The CLI is the
self-contained product; the MCP server is a thin protocol adapter that
registers a `steam_games` tool, validates arguments against a typed schema,
delegates to `steam-core`, and returns a structured result to any compliant
MCP client. The Steam Web API key is supplied via the `STEAM_API_KEY`
environment variable and is never logged. All upstream and validation
failures are mapped to distinguishable, named error categories. End-to-end
latency target is < 5 s for libraries up to 1000 games (SC-001).

## Technical Context

**Language/Version**: Rust 1.75+ (stable, 2021 edition)
**Primary Dependencies**:
- `steam-core` (internal lib): `reqwest` (HTTPS to Steam), `serde` + `serde_json`,
  `tokio` (async runtime), `thiserror` (error categories), `tracing` (structured logs),
  `url` (query construction).
- `steam-cli` (bin): `clap` v4 (derive args), depends on `steam-core`.
- `steam-mcp` (bin): `rmcp` (official Rust MCP SDK, stdio transport),
  `schemars` (JSON Schema for tool I/O), depends on `steam-core`.

**Storage**: N/A — stateless; runtime only reads env var, makes outbound HTTPS.
**Testing**: `cargo test` (unit per crate), `assert_cmd` + `predicates` (CLI
integration), `wiremock` (mocked Steam HTTP for happy path + every error
class). MCP layer covered by an in-process integration test that drives the
server over an in-memory transport.
**Target Platform**: Linux, macOS, Windows. MCP transport is stdio (the
universally supported MCP transport for local servers).
**Project Type**: Cargo workspace — one library (`steam-core`) + two
binaries (`steam-cli`, `steam-mcp`). Honors variant requirement of
"applied logic + protocol adapter" with the protocol adapter as the thin
crate.
**Performance Goals**: 1000-game library response delivered to the AI client
in under 5 s end-to-end (SC-001), single outbound Steam request per
invocation.
**Constraints**:
- API key MUST NOT appear in any log line, error message, or trace span.
- MCP stdio protocol owns `stdout`; all server logs MUST go to `stderr`.
- CLI exits with code 0 on success, non-zero per error category on failure
  (SC-005). Distinct exit codes per category aid scripting.
- "Profile not accessible" vs "library is empty" MUST be distinct outcomes.
- Tool input must be schema-validated by the MCP layer before reaching
  `steam-core` (FR-006).
**Scale/Scope**: Single demonstrator machine, single concurrent user,
libraries up to 1000+ games per call (FR-012). No persistent state, no
multi-tenant deployment.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

**Stack mismatch note**: The repository's constitution v1.0.1 was authored
for the unrelated *Kuwait Experience Platform* (NestJS + React + TypeORM
monorepo). The five Core Principles are evaluated below against this Rust
CLI + MCP feature in spirit, not literally. The hard stack mandate
("TypeScript + NestJS 8 + React 17") does not apply to this repository — the
spec itself fixes the language to Rust. This is recorded in **Complexity
Tracking** rather than as a violation.

| Principle | Application to this feature | Status |
|-----------|------------------------------|--------|
| I. Modular Domain Architecture | Cargo workspace splits domain (`steam-core` library) from adapters (`steam-cli`, `steam-mcp` binaries). Protocol code never leaks into core; core never imports MCP/CLI types. | PASS |
| II. Type Safety & Input Validation | Rust's type system replaces TS. All external input is validated at the boundary: CLI args via `clap` typed derive, MCP tool input via JSON Schema generated from `schemars`-annotated request struct, Steam API responses via `serde` with `#[serde(deny_unknown_fields)]` where size-bounded. No `unwrap()`/`expect()` on user- or network-facing paths; all fallible boundaries return typed errors. | PASS |
| III. Test Discipline | `cargo test` per crate. Mandatory coverage: each `ErrorCategory` variant has an integration test (FR-009), happy path with mocked 1000-game library (SC-001 + FR-012), CLI exit-code matrix (SC-005), MCP schema rejection of malformed input (FR-006). External Steam HTTP is mocked via `wiremock`; never call live Steam in CI. | PASS |
| IV. API Contract & Documentation | MCP tool descriptor (`name`, `description`, `inputSchema`, `outputSchema`) is the contract — generated from typed request/result structs via `schemars`, exported into `contracts/mcp-tool-schema.json`. CLI contract documented in `contracts/cli-contract.md` (args, flags, exit codes, JSON output shape). Both are the canonical interface; breaking changes require updating these files in the same PR. | PASS |
| V. Configuration Hygiene & Observability | `STEAM_API_KEY` read once at startup; key value is masked in every log/trace span (key replaced by `***` before `tracing::field` capture). MCP server emits one `tracing` event per invocation containing timestamp, steam ID, outcome category, and duration — to `stderr` only (FR-008). No silent error swallowing; every fallible boundary returns `Result<_, SteamError>`. | PASS |

**Result**: All five principles honored. Constitution stack mandate is
inapplicable to this repository (documented in Complexity Tracking, not a
violation).

## Project Structure

### Documentation (this feature)

```text
specs/002-steam-games-mcp/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/           # Phase 1 output
│   ├── mcp-tool-schema.json
│   ├── cli-contract.md
│   └── steam-api.md
└── tasks.md             # Phase 2 output (created by /speckit-tasks)
```

### Source Code (repository root)

```text
Cargo.toml                          # workspace root
README.md                           # setup + MCP client registration (FR-010, FR-011)
crates/
├── steam-core/                     # domain library — Steam API client + types
│   ├── Cargo.toml
│   ├── src/
│   │   ├── lib.rs
│   │   ├── client.rs               # HTTP client, GetOwnedGames call
│   │   ├── model.rs                # SteamId, OwnedGame, OwnedGames
│   │   ├── error.rs                # SteamError + ErrorCategory enum
│   │   └── api_key.rs              # zeroizing wrapper, never Debug-prints
│   └── tests/
│       └── client_integration.rs   # wiremock-driven cases
├── steam-cli/                      # standalone CLI binary (User Story 2)
│   ├── Cargo.toml
│   ├── src/
│   │   ├── main.rs
│   │   ├── args.rs                 # clap derive
│   │   ├── output.rs               # human + json formatters
│   │   └── exit.rs                 # ErrorCategory -> exit code
│   └── tests/
│       └── cli.rs                  # assert_cmd, exit code matrix
└── steam-mcp/                      # MCP protocol adapter binary (User Story 1)
    ├── Cargo.toml
    ├── src/
    │   ├── main.rs                 # rmcp stdio server bootstrap
    │   ├── server.rs               # tool registry
    │   ├── tool.rs                 # steam_games tool: req/resp structs (+schemars)
    │   └── logging.rs              # tracing -> stderr, key redaction
    └── tests/
        └── tool.rs                 # in-process MCP roundtrip
```

**Structure Decision**: Cargo workspace with three crates. `steam-core` holds
all applied logic (Steam Web API access, domain types, error categories) and
is the *only* crate that talks to Steam. `steam-cli` and `steam-mcp` are
independent adapter binaries that both link `steam-core` — neither adapter
calls the other, satisfying the variant's "CLI works standalone" requirement
(US2) while keeping the MCP layer thin enough to genuinely be a *protocol
adapter*, not a business-logic owner. The Rust workspace layout is the
direct analogue of Constitution Principle I (modular domain split) for this
stack.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Constitution stack mandate (TypeScript/NestJS/React) is not followed | The spec fixes the language to Rust per the user's lab variant; the constitution was authored for a different repository and ships in this repo as a side effect of using the same Spec Kit toolchain. Honoring the *principles* (modular split, type safety, validation, test discipline, config hygiene, observability) is meaningful; honoring the literal stack list is not — there is no NestJS service to extend. | Re-implementing in TypeScript was rejected: the variant explicitly mandates Rust, and a TS port would defeat the lab's purpose. |
| Two binaries instead of one | Variant requires the CLI to work as a self-contained product **independently** of the MCP layer (US2, FR-002–FR-004), while the MCP server must also be a registerable, schema-typed tool (US1, FR-005, FR-006). A single binary that multiplexes CLI + MCP modes would couple the two concerns the variant asks us to separate. | A single multi-mode binary (`steam --mcp` vs `steam <id>`) was rejected: it muddles the "applied logic + protocol adapter" separation and forces the CLI's arg parser to coexist with the MCP stdio loop. |
