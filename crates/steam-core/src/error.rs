//! Error taxonomy shared by all `steam-core` callers.
//!
//! `ErrorCategory` is the single source of truth for failure mapping;
//! CLI exit codes and MCP error envelopes both derive from it (see
//! `contracts/cli-contract.md` and `contracts/mcp-tool-schema.json`).
//!
//! `SteamError` is the concrete error returned from `steam-core` APIs.
//! It carries a category and a static, category-only message — it
//! never stores response bodies, header values, or the Steam API key.

use std::fmt;

/// Closed taxonomy of failure modes surfaced by `steam-core` and its
/// adapters. Every variant is reachable in CI by an integration test
/// (Constitution Principle III).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCategory {
    MissingCredentials,
    InvalidIdentifier,
    ProfileNotAccessible,
    UpstreamRateLimit,
    UpstreamFailure,
    NetworkFailure,
    MalformedUpstream,
    SchemaValidation,
}

impl ErrorCategory {
    /// PascalCase variant name. Matches the `ErrorEnvelope.category`
    /// enum in `contracts/mcp-tool-schema.json` byte-for-byte.
    pub const fn as_str(self) -> &'static str {
        match self {
            ErrorCategory::MissingCredentials => "MissingCredentials",
            ErrorCategory::InvalidIdentifier => "InvalidIdentifier",
            ErrorCategory::ProfileNotAccessible => "ProfileNotAccessible",
            ErrorCategory::UpstreamRateLimit => "UpstreamRateLimit",
            ErrorCategory::UpstreamFailure => "UpstreamFailure",
            ErrorCategory::NetworkFailure => "NetworkFailure",
            ErrorCategory::MalformedUpstream => "MalformedUpstream",
            ErrorCategory::SchemaValidation => "SchemaValidation",
        }
    }

    /// Kebab-case spelling used by the CLI stderr line
    /// (`error: <kebab-category>: <message>`).
    pub const fn as_kebab(self) -> &'static str {
        match self {
            ErrorCategory::MissingCredentials => "missing-credentials",
            ErrorCategory::InvalidIdentifier => "invalid-identifier",
            ErrorCategory::ProfileNotAccessible => "profile-not-accessible",
            ErrorCategory::UpstreamRateLimit => "upstream-rate-limit",
            ErrorCategory::UpstreamFailure => "upstream-failure",
            ErrorCategory::NetworkFailure => "network-failure",
            ErrorCategory::MalformedUpstream => "malformed-upstream",
            ErrorCategory::SchemaValidation => "schema-validation",
        }
    }

    /// Static, category-only message. MUST NOT contain the API key,
    /// the raw upstream body, or any header value (data-model.md
    /// §ErrorCategory contract, Constitution Principle V).
    pub const fn message(self) -> &'static str {
        match self {
            ErrorCategory::MissingCredentials => "Steam API key not configured",
            ErrorCategory::InvalidIdentifier => "Steam ID must be a 17-digit number",
            ErrorCategory::ProfileNotAccessible => "Profile is private or otherwise inaccessible",
            ErrorCategory::UpstreamRateLimit => "Steam rate-limited the request",
            ErrorCategory::UpstreamFailure => "Steam upstream returned an error",
            ErrorCategory::NetworkFailure => "Network failure contacting Steam",
            ErrorCategory::MalformedUpstream => "Steam returned a malformed response",
            ErrorCategory::SchemaValidation => "Tool arguments did not match the declared schema",
        }
    }
}

impl fmt::Display for ErrorCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Concrete error returned by `steam-core` APIs.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{category}: {message}")]
pub struct SteamError {
    pub category: ErrorCategory,
    pub message: String,
}

impl SteamError {
    /// Build a `SteamError` from a category using the category's
    /// canonical static message. This is the only constructor; raw
    /// upstream strings MUST NOT be passed in.
    pub fn new(category: ErrorCategory) -> Self {
        Self {
            category,
            message: category.message().to_string(),
        }
    }
}

impl From<ErrorCategory> for SteamError {
    fn from(category: ErrorCategory) -> Self {
        Self::new(category)
    }
}
