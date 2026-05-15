# Steam Games MCP

A Rust workspace that exposes a Steam-library lookup via two adapters
backed by the same `steam-core` domain library:

- `steam-mcp` — MCP-protocol server registering a `steam_games` tool
  over stdio. Consumed by AI clients (Claude Code, Claude Desktop,
  Continue, Copilot Chat with MCP enabled, …).
- `steam-cli` — standalone CLI binary that prints the same data to a
  terminal (human-readable or `--format json`).

The canonical specification lives in
[`specs/002-steam-games-mcp/`](specs/002-steam-games-mcp). The
quickstart in
[`specs/002-steam-games-mcp/quickstart.md`](specs/002-steam-games-mcp/quickstart.md)
is the source of truth for end-to-end demo instructions; this README is
a derived, abbreviated copy that points at it.

## Prerequisites

| Requirement | Why | How to obtain |
|-------------|-----|---------------|
| Rust toolchain (stable, `>= 1.75`) | Build both binaries. | `rustup toolchain install stable` or [rustup.rs](https://rustup.rs). |
| Steam Web API key | Authenticates `GetOwnedGames` calls. | Register at <https://steamcommunity.com/dev/apikey> (Steam account with phone verification required). |
| Target SteamID64 | Subject of the lookup. | Resolve via the user's profile URL or [steamid.io](https://steamid.io). |
| MCP-compatible client (for the MCP demo) | Consumer of the tool. | Claude Code, Claude Desktop, Continue, Copilot Chat, … |

## Build

```bash
cargo build --release
```

Produces:

- `target/release/steam-cli`
- `target/release/steam-mcp`

Note the **absolute path** to each binary — MCP clients require
absolute paths in their configuration.

The repository also ships a [`justfile`](justfile) with the usual
recipes (`just build`, `just test`, `just lint`, `just fmt`,
`just run-cli`, `just run-mcp`).

## Steam API key

```bash
export STEAM_API_KEY="paste-your-key-here"
```

The key is never written to disk by this project, never logged, never
appears in any error message or any MCP tracing field. It MUST be set
in any shell that runs `steam-cli` directly, and MUST be inherited (or
explicitly forwarded via the host's MCP `env` block) by the process
that spawns `steam-mcp`.

## CLI smoke test

```bash
./target/release/steam-cli 76561197960287930
```

Exits `0` with the header `Games owned by <ID>: <COUNT>` on stdout
followed by one line per game (tab-separated: `<APP_ID>\t<NAME>\t<HOURS> h`).

JSON form (for piping into other tools):

```bash
./target/release/steam-cli 76561197960287930 --format json | jq '.game_count, .games[0]'
```

`--format json` emits exactly one JSON document conforming to the
`SteamGamesResult` schema in
[`contracts/mcp-tool-schema.json`](specs/002-steam-games-mcp/contracts/mcp-tool-schema.json),
so the CLI and MCP adapters return byte-compatible JSON.

## Register the MCP server with an AI client

### Claude Code (`~/.config/claude-code/mcp.json`)

```json
{
  "mcpServers": {
    "steam-games": {
      "command": "/absolute/path/to/target/release/steam-mcp",
      "env": {
        "STEAM_API_KEY": "paste-your-key-here"
      }
    }
  }
}
```

### Claude Desktop

Same shape under `mcpServers` in `claude_desktop_config.json`. Restart
the desktop client after saving.

### Continue / Copilot Chat / other hosts

Add an MCP server entry pointing to the absolute `steam-mcp` binary
path and forward `STEAM_API_KEY` in the env block. Hosts that do not
support per-server env vars: export `STEAM_API_KEY` in the shell that
launched the host process.

Print the live JSON schema of the registered tool with:

```bash
./target/release/steam-mcp --print-schema
```

## Error classes & CLI exit codes

Source of truth: [`contracts/cli-contract.md`](specs/002-steam-games-mcp/contracts/cli-contract.md).

| Exit | Category | Trigger |
|:----:|----------|---------|
| `0` | — | Success (`game_count == 0` is still success). |
| `2` | `InvalidIdentifier` | `STEAM_ID` did not match `^[0-9]{17}$` or failed the lower-bound check. |
| `3` | `MissingCredentials` | `STEAM_API_KEY` unset or empty. |
| `4` | `ProfileNotAccessible` | Steam returned `response: {}` (private / restricted profile). |
| `5` | `UpstreamRateLimit` | Steam returned HTTP 429. |
| `6` | `UpstreamFailure` | Steam returned any other non-2xx. |
| `7` | `NetworkFailure` | Connection / timeout / TLS failure before a response was received. |
| `8` | `MalformedUpstream` | Body did not parse or violated `game_count == games.len()`. |
| `1` | — | Reserved for a top-level panic. Should not be reachable in normal operation. |
| `64` | — | Default `clap` parse error from `--help`/`--version`/bad flags. |

On failure the CLI writes exactly one line to stderr:

```text
error: <kebab-category>: <static message>
```

The MCP adapter returns the same taxonomy via the `ErrorEnvelope`
shape:

```json
{ "error": { "category": "ProfileNotAccessible", "message": "Profile is private or otherwise inaccessible" } }
```

`SchemaValidation` is reachable only from the MCP adapter (the CLI
rejects bad input via `clap` first).

## Troubleshooting

| Symptom | Likely cause | Fix |
|---------|--------------|-----|
| Client lists the server but tool calls fail with `MissingCredentials`. | `STEAM_API_KEY` not inherited by the host. | Set it in the host's MCP config `env` block, or export it in the shell that launched the host. |
| `error: invalid-identifier` on a 17-character input. | Leading/trailing whitespace or a Unicode digit lookalike. | Trim the value; only ASCII `[0-9]` is accepted. |
| `error: malformed-upstream`. | Steam returned a body shape `steam-core` did not expect (very rare). | Re-run with `--verbose`; capture stderr; open an issue with the redacted log. The Steam API key remains masked as `***`. |
| Tool calls take > 5 s. | Slow network or a 1000+ game library on a constrained link. | Default HTTP timeout is 5 s; override via `STEAM_HTTP_TIMEOUT_MS` (milliseconds). |

## Repository layout

```text
crates/
  steam-core/   library: HTTP client, domain types, ErrorCategory
  steam-cli/    binary:  terminal adapter (User Story 2)
  steam-mcp/    binary:  MCP stdio adapter (User Story 1)
specs/002-steam-games-mcp/
  spec.md  plan.md  research.md  data-model.md  quickstart.md  tasks.md
  contracts/
    cli-contract.md          authoritative CLI flags / exit codes
    mcp-tool-schema.json     authoritative MCP tool schema
```

## License

Dual-licensed under either of:

- Apache License, Version 2.0
- MIT License

at your option.
