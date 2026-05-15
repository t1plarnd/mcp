# Quickstart — Steam Games MCP Server

Target audience: a second engineer cloning this repository for the first
time and trying to reach a working MCP demo. The 15-minute budget in
SC-004 is the success criterion for this document.

## Prerequisites

| Requirement | Why | How to obtain |
|-------------|-----|----------------|
| Rust toolchain (stable, `>=1.75`) | Build both binaries. | `rustup toolchain install stable` or [rustup.rs](https://rustup.rs). |
| A Steam Web API key | Authenticates `GetOwnedGames` calls. | Register one at `https://steamcommunity.com/dev/apikey` (requires a Steam account with phone verification). |
| A known target SteamID64 | Subject of the demo lookup. | Resolve via [steamid.io](https://steamid.io) or the user's profile URL. |
| An MCP-compatible client | Consumer of the tool. | Any of: Claude Code (`claude-code`), Claude Desktop, Continue, GitHub Copilot Chat with MCP enabled. |

## 1. Clone and build

```bash
git clone <this-repo-url> steam-games-mcp
cd steam-games-mcp
cargo build --release
```

Builds produce two binaries:

- `target/release/steam-cli`
- `target/release/steam-mcp`

Note the **absolute path** to each — MCP clients need an absolute path
in their configuration.

## 2. Provide the Steam Web API key

```bash
export STEAM_API_KEY="paste-your-key-here"
```

The key is never written to disk by this project. The variable MUST be
set in any shell that runs `steam-cli` directly and MUST be inherited
by the MCP client process so the spawned `steam-mcp` server sees it.

## 3. Smoke-test the CLI (User Story 2)

```bash
./target/release/steam-cli 76561197960287930
```

Expected:

- Exit code `0`.
- Stdout begins with `Games owned by 76561197960287930: <COUNT>`.
- A list of games follows (or just the header line for a zero-game
  account).

JSON form (for piping into other tools):

```bash
./target/release/steam-cli 76561197960287930 --format json | jq '.game_count, .games[0]'
```

## 4. Exercise an error class (User Story 3 / SC-003)

```bash
unset STEAM_API_KEY
./target/release/steam-cli 76561197960287930
echo $?       # 3 -- MissingCredentials
```

Repeat with: a 16-digit ID (expect `2`), a known private profile
(expect `4`), `--format json` to confirm the structured error appears
on stderr.

## 5. Register the MCP server with the AI client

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

### Claude Desktop (`claude_desktop_config.json`)

Same shape under the `mcpServers` key. Restart the desktop client after
saving.

### Continue / Copilot / other hosts

Add an MCP server entry pointing to the absolute `steam-mcp` binary
path and forwarding `STEAM_API_KEY` in the env block. Hosts that do
not support per-server env vars: export `STEAM_API_KEY` in the shell
that launched the host process.

## 6. Demonstrate the MCP flow (User Story 1)

In the AI client's chat, prompt:

```text
Using the steam_games tool, list the games owned by Steam user 76561197960287930.
```

Expected:

- The model calls `steam_games` with that argument.
- The client surfaces a structured list of titles and playtimes.
- The `steam-mcp` process emits exactly one structured log line on
  stderr containing the timestamp, the steam id, `outcome=ok`, and
  the call duration — proving the tool was actually invoked (FR-008,
  SC-002).

If the host shows the raw tool call/result, the result payload conforms
to `contracts/mcp-tool-schema.json` `SteamGamesResult`.

## 7. Live-change demonstration (SC-002)

1. Switch the target Steam profile from public to private (or query a
   different SteamID64).
2. Ask the model again.
3. The reply changes on the next call — for the private switch, the
   error envelope `category: ProfileNotAccessible` is returned and the
   model relays a "profile not accessible" answer. This proves the
   call is live, not cached or hallucinated.

## 8. Stop the server

The MCP server lifecycle is owned by the host: closing the client
session terminates `steam-mcp`. No background daemons remain.

## Troubleshooting

| Symptom | Likely cause | Fix |
|---------|--------------|-----|
| Client lists the server but tool calls fail with `MissingCredentials`. | `STEAM_API_KEY` not inherited by the host. | Set it in the host's MCP config `env` block (preferred) or export it in the shell that launched the host. |
| `error: invalid-identifier` on a 17-character input. | Leading/trailing whitespace or a Unicode digit lookalike. | Trim the value; only ASCII `[0-9]` is accepted. |
| `error: malformed-upstream`. | Steam returned a body shape `steam-core` did not expect (very rare). | Re-run with `--verbose`; capture stderr; open an issue with the redacted log. The Steam API key remains masked as `***`. |
| Tool calls take > 5 s. | Slow network or a 1000+ game library on a constrained link. | The HTTP timeout is 5 s; raise it locally via the `STEAM_HTTP_TIMEOUT_MS` env var (see CLI `--help`) if needed for diagnosis. |

## What success looks like

A reviewer can:

1. Follow §1–§5 in under 15 minutes (SC-004).
2. Trigger every error class in §4 within 30 seconds each (SC-003).
3. Watch §6 produce a live-sourced answer with a matching server log
   line (SC-002, FR-008).
