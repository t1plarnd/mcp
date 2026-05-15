# CLI Contract — `steam-cli`

Canonical interface contract for the standalone CLI binary (User Story
2). The MCP server adapter is NOT a consumer of this contract — both
binaries depend on the same `steam-core` library; this document only
governs what a human or a script invoking `steam-cli` from a shell may
rely on.

## Invocation

```text
steam-cli <STEAM_ID> [--format json|human] [--verbose]
steam-cli --help
steam-cli --version
```

## Arguments

| Argument | Required | Type | Description |
|----------|:--------:|------|-------------|
| `STEAM_ID` | yes (positional) | string | 17-digit SteamID64. Validated by `^[0-9]{17}$` before any network call. (FR-002) |

## Flags

| Flag | Default | Description |
|------|---------|-------------|
| `--format <json\|human>` | `human` | Output mode. `human` writes a table-like, ANSI-decoration-free, line-oriented list to stdout; `json` writes a single JSON document conforming to the `SteamGamesResult` schema in `mcp-tool-schema.json`. (FR-003, US2 acceptance #2) |
| `--verbose` | off | Raises `tracing` log level on stderr from `INFO` to `DEBUG`. Does not affect stdout. |
| `--help` | n/a | Prints usage, all flags, required environment variables, exit codes, and an example invocation. (US2 acceptance #3, FR-011 in spirit) |
| `--version` | n/a | Prints the crate version. |

## Environment variables

| Name | Required | Notes |
|------|:--------:|-------|
| `STEAM_API_KEY` | yes | Steam Web API key. MUST NOT be passed as a CLI argument (would leak into shell history). MUST NOT appear in any log line or any error message. (FR-007) |
| `RUST_LOG` | no | Standard `tracing-subscriber` filter. Overrides `--verbose` when present. |
| `STEAM_HTTP_TIMEOUT_MS` | no | Override the default 5000 ms HTTP timeout for the Steam Web API call. Diagnostic escape hatch (quickstart.md §Troubleshooting). |
| `STEAM_API_BASE_URL` | no | Override the Steam Web API base URL. Test-only injection point (used by `assert_cmd` integration tests with `wiremock`); not part of the supported runtime contract. |

## Stdout contract — `--format human`

- First line: `Games owned by <STEAM_ID>: <COUNT>`.
- One blank line.
- For each game, one line: `<APP_ID>\t<NAME>\t<PLAYTIME_HOURS> h`.
  - `PLAYTIME_HOURS` is `playtime_minutes / 60`, integer-truncated, with
    `0 h` for never-played titles.
- The list MUST NOT be sorted differently from Steam's response order
  (deterministic for a fixed library snapshot).

## Stdout contract — `--format json`

- Exactly one JSON document, terminated by a single `\n`.
- Document conforms to the `SteamGamesResult` schema in
  `contracts/mcp-tool-schema.json`. The MCP adapter relies on this
  fidelity when (and only when) a future variant wires the MCP server
  to invoke the CLI as a subprocess instead of linking `steam-core`
  directly.

## Stderr contract

- Reserved for `tracing` events and human-facing error lines.
- On failure: exactly one line of the form
  `error: <category>: <message>` (lowercase `category`, e.g. `error: profile-not-accessible: Profile is private or otherwise inaccessible`).
- The Steam API key MUST NOT appear on stderr under any circumstance.

## Exit codes

Authoritative source. Matches the table in `research.md` §7 and
`data-model.md` `ErrorCategory`.

| Code | Meaning |
|:----:|---------|
| `0`  | Success. Game list (possibly empty) printed on stdout. |
| `2`  | `InvalidIdentifier` — `STEAM_ID` did not match `^[0-9]{17}$` or failed the lower-bound check. |
| `3`  | `MissingCredentials` — `STEAM_API_KEY` is unset or empty. |
| `4`  | `ProfileNotAccessible` — Steam returned `response: {}`. |
| `5`  | `UpstreamRateLimit` — Steam returned HTTP 429. |
| `6`  | `UpstreamFailure` — Steam returned any other non-2xx. |
| `7`  | `NetworkFailure` — connection / timeout / TLS failure before a response was received. |
| `8`  | `MalformedUpstream` — response did not parse or violated `game_count == games.len()`. |
| `1`  | Reserved for unexpected internal panics caught by a top-level handler. SHOULD NOT be reachable in normal operation. |
| `64` | `--help`/`--version` parse error from `clap` (default `clap` behavior; unchanged). |

`0` is produced if and only if `STEAM_API_KEY` is set, `STEAM_ID` is
syntactically valid, and Steam returned a non-private response — even
if `game_count` is zero. (SC-005)

## Examples

```bash
# Human output to terminal.
export STEAM_API_KEY="$(pass show steam/web-api-key)"
steam-cli 76561197960287930

# JSON output piped to jq.
steam-cli 76561197960287930 --format json | jq '.game_count'

# Reachability check for the missing-credentials error class (SC-003).
unset STEAM_API_KEY
steam-cli 76561197960287930
echo $?   # 3
```
