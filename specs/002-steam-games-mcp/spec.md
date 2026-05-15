# Feature Specification: Steam Games MCP Server

**Feature Branch**: `002-steam-games-mcp`
**Created**: 2026-05-16
**Status**: Draft
**Input**: User description: "MCP server for my own CLI tool. Tool written in Rust. Via Steam API fetches games list for user. Need to create both."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - AI client retrieves user's Steam game library (Priority: P1)

A developer using an MCP-capable AI client (such as Claude Code, GitHub Copilot, or another MCP host) asks the assistant to list the games owned by a given Steam user. The assistant discovers the registered `steam_games` tool exposed by the MCP server, calls it with the supplied Steam identifier, and receives a structured list of owned games (titles, app IDs, playtime). The assistant relays the answer to the developer with information that the model could not have produced from its own training data.

**Why this priority**: This is the core protocol-integration value of the variant. Without this flow, neither the CLI's purpose nor the MCP layer is demonstrated. It alone constitutes a viable demo.

**Independent Test**: Connect the MCP server to any compliant MCP client, prompt the model to list a specific Steam user's games, and verify the model's answer contains real per-account data that matches an independent Steam profile lookup. Server logs must show the tool was actually invoked.

**Acceptance Scenarios**:

1. **Given** the MCP server is running and registered in the client, **When** the user asks the AI to show games for a known public Steam profile, **Then** the AI returns a list of games sourced from the live Steam API and the server log records the invocation with parameters.
2. **Given** the MCP server is running, **When** the AI calls the tool with a valid Steam identifier, **Then** the response includes at minimum: app ID, game title, and total playtime per game.
3. **Given** the response payload is returned to the AI, **When** the model formats its reply, **Then** the list reflects the current Steam library state at call time (not a cached or hallucinated list).

---

### User Story 2 - Direct CLI usage from terminal (Priority: P2)

A developer runs the standalone CLI tool from a terminal, passing a Steam identifier as an argument, and receives the same owned-games list directly on stdout. This proves the CLI is a self-contained product independent of the MCP layer.

**Why this priority**: The lab variant explicitly requires that the CLI work as a standalone product before the protocol layer is added. It also enables manual debugging and demonstrates separation between business logic and protocol adapter.

**Independent Test**: Run the CLI binary with `--steam-id <id>` (or equivalent), confirm a non-zero list of games is printed in a documented format, and confirm exit code 0 on success.

**Acceptance Scenarios**:

1. **Given** a valid Steam identifier and a valid API key in the environment, **When** the CLI is invoked with the identifier, **Then** the list of owned games is printed and the process exits with code 0.
2. **Given** the user requests structured output, **When** the CLI is invoked with a JSON output flag, **Then** the output is valid JSON consumable by other programs (including the MCP adapter).
3. **Given** the user runs `--help`, **When** the help text is produced, **Then** all supported arguments, flags, and the expected environment variables are documented.

---

### User Story 3 - Graceful handling of error conditions (Priority: P3)

When the request cannot be fulfilled — invalid Steam identifier, private profile, missing or revoked API key, network failure, or rate-limit response from Steam — both the CLI and the MCP tool surface a clear, structured error rather than crashing or producing misleading data.

**Why this priority**: Required by the variant's demonstration list ("incorrect parameters, empty input, exception handling, structured result"). Lifts the project from "happy path only" to a defensible MVP.

**Independent Test**: Invoke the CLI and the MCP tool with each error class (invalid ID, private profile, missing key, network down, simulated 429) and verify each path returns a structured error with an identifiable error code or category, and a non-zero CLI exit code.

**Acceptance Scenarios**:

1. **Given** the API key environment variable is missing, **When** the CLI or MCP tool is invoked, **Then** an error indicating missing credentials is returned and no outbound request to Steam is made.
2. **Given** the target Steam profile is private, **When** the games endpoint returns an empty / restricted response, **Then** the tool returns a "profile not accessible" error distinguishable from "user has no games".
3. **Given** Steam returns a non-success HTTP status, **When** the failure is observed, **Then** the tool surfaces the status category (auth, rate-limit, server) without leaking the API key.

---

### Edge Cases

- User has zero owned games (valid public profile, empty library) — must be distinguishable from "private profile".
- Steam identifier supplied as vanity URL name rather than 17-digit SteamID64.
- Very large libraries (1000+ owned games) — response must remain bounded and not truncate silently.
- Steam API returns partial / malformed JSON — must fail loudly, not return garbage.
- MCP client sends extra or unknown arguments — must be rejected by schema validation before reaching the CLI.
- Concurrent invocations from the same MCP client.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST expose a tool that retrieves the list of games owned by a specified Steam user from the live Steam Web API.
- **FR-002**: CLI MUST accept a Steam user identifier as a required argument and produce a list of owned games on standard output.
- **FR-003**: CLI MUST support at least two output formats: a human-readable form for direct terminal use and a structured form (JSON) consumable by the MCP adapter and other programs.
- **FR-004**: CLI MUST exit with code 0 on success and a non-zero code on any failure, with the failure reason emitted in the structured form.
- **FR-005**: MCP server MUST register the games-lookup capability as a named MCP tool with a typed argument schema (Steam identifier, optional output options) and a typed result schema (list of games with at least app ID, title, and playtime).
- **FR-006**: MCP server MUST validate incoming tool arguments against the declared schema and reject malformed calls before invoking the CLI.
- **FR-007**: System MUST read the Steam Web API key from an environment variable; the key MUST NOT be committed to the repository or written into logs.
- **FR-008**: System MUST log each tool invocation (timestamp, requested Steam identifier, outcome category, duration) at the MCP server layer, sufficient to prove during the demo that the AI client actually invoked the tool.
- **FR-009**: System MUST surface distinguishable error categories: missing credentials, invalid identifier, profile not accessible, upstream rate-limit, upstream failure, network failure.
- **FR-010**: MCP server MUST be installable into a standard MCP-compatible client by editing the client's MCP configuration; setup steps MUST be documented in the project README.
- **FR-011**: README MUST list all external dependencies (Steam Web API key, Rust toolchain, MCP runtime / SDK, any required client) and provide reproducible startup instructions.
- **FR-012**: System MUST tolerate Steam libraries of at least 1000 owned games in a single response without truncating game records silently.

### Key Entities *(include if feature involves data)*

- **Steam User**: The owner of the game library. Identified by a Steam identifier. Profile visibility determines whether the library is retrievable.
- **Owned Game**: A single entry in the user's library. Carries at least: app ID, game title, total playtime. May carry additional optional attributes (last-played timestamp, icon URL) when supplied by the upstream API.
- **MCP Tool Descriptor**: Protocol-level declaration the AI client sees. Contains tool name, human-readable description, input argument schema, and output result schema.
- **API Credential**: Secret used to authenticate against the Steam Web API. Lives only in the runtime environment; never persisted by the project.
- **Tool Invocation Record**: Server-side log entry produced on each call; used during demonstration to prove a real, non-hallucinated invocation occurred.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For a public Steam profile with up to 1000 owned games, the AI client receives a complete, structured response in under 5 seconds end-to-end (AI request → MCP tool → Steam API → AI response), on a typical broadband network.
- **SC-002**: During the live demonstration, the instructor can change a property of the target Steam account (e.g., toggle profile visibility, or query a different identifier) and the AI's answer reflects that change on the very next call, proving the data is sourced live rather than from model knowledge.
- **SC-003**: Every error class enumerated in FR-009 is reachable in under 30 seconds of guided testing and yields a structured, non-crashing response distinguishable from a successful one.
- **SC-004**: A second person, following only the README, can clone the repository, supply their own Steam Web API key, register the MCP server in a compliant MCP client, and successfully list games for one Steam user in under 15 minutes.
- **SC-005**: 100% of CLI failures produce a non-zero exit code; 0% of successful runs produce a non-zero exit code (no false negatives, no false positives) across the documented test scenarios.

## Assumptions

- The MCP server and CLI run locally on the demonstrator's machine; remote hosting and multi-tenant deployment are out of scope for this lab.
- The Steam Web API key is provided by the student (or, per the methodical document's allowance for the OpenAI variant, may be requested from the instructor); the project does not attempt to obtain one on the user's behalf.
- The target Steam user is identified by their SteamID64 in the primary flow. Vanity URL resolution may be supported as an extension but is not required for the MVP.
- The Steam Web API endpoint used is the public "owned games" endpoint; OAuth-based Steam login is not required.
- Only the AI-client → MCP server → CLI → Steam API direction is in scope; there is no need to push data back into Steam.
- The CLI is implemented in Rust (per the user's stated variant), and the MCP server may be either a thin Rust process speaking MCP directly, or a separate process that wraps and invokes the Rust CLI as a subprocess — either fulfils the variant's "applied logic + protocol adapter" separation.
- The MCP-compatible client used for the demonstration is any tool that supports MCP server registration (e.g., a Claude / Copilot / Continue-style host); the project does not implement its own MCP client.
- A "profile not accessible" outcome (private profile, friends-only, etc.) is treated as a distinct error class, not as a success with an empty list.
