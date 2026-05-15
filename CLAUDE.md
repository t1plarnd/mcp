# CLAUDE.md — Agent Context

This file gives any AI coding agent (Claude Code, Copilot, Continue,
etc.) the minimum context to be useful in this repository.

## Project

A Rust workspace delivering a standalone CLI for Steam library lookups
plus an MCP-protocol server that exposes the same capability to AI
clients as a registered tool. Stack: Rust (stable). No JavaScript, no
Node, no NestJS — the repository's `.specify/memory/constitution.md` is
inherited from an unrelated TypeScript project and only its *principles*
apply here, not its literal stack list.

## Active Spec

<!-- SPECKIT START -->
- Feature: `002-steam-games-mcp` — Steam Games MCP Server
- Plan: [specs/002-steam-games-mcp/plan.md](specs/002-steam-games-mcp/plan.md)
- Spec: [specs/002-steam-games-mcp/spec.md](specs/002-steam-games-mcp/spec.md)
- Research: [specs/002-steam-games-mcp/research.md](specs/002-steam-games-mcp/research.md)
- Data model: [specs/002-steam-games-mcp/data-model.md](specs/002-steam-games-mcp/data-model.md)
- Contracts: [specs/002-steam-games-mcp/contracts/](specs/002-steam-games-mcp/contracts/)
- Quickstart: [specs/002-steam-games-mcp/quickstart.md](specs/002-steam-games-mcp/quickstart.md)
<!-- SPECKIT END -->

## Conventions

- Cargo workspace under `crates/`: `steam-core` (library), `steam-cli`
  (binary), `steam-mcp` (binary). Adapters depend on `steam-core`;
  adapters do not depend on each other.
- Secrets live in env vars only. `STEAM_API_KEY` is never logged, never
  stored in errors, and never passed as a CLI argument.
- MCP stdio: server logs go to `stderr`; `stdout` is owned by the
  protocol.
- Error categories are the single source of truth in
  `steam-core::ErrorCategory`. CLI exit codes and MCP error envelopes
  both derive from it (see `contracts/cli-contract.md` and
  `contracts/mcp-tool-schema.json`).

## Workflow

Spec Kit drives the feature lifecycle:
`/speckit-specify → /speckit-clarify (if needed) → /speckit-plan →
/speckit-tasks → /speckit-implement`.
