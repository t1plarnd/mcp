//! CLI-side exit-code map (T035). Source of truth for the table is
//! `contracts/cli-contract.md`; mapping is enumerated rather than
//! arithmetic so any future `ErrorCategory` variant forces a compile
//! error here instead of silently defaulting to `1`.

use steam_core::ErrorCategory;

/// Translate an `ErrorCategory` to the documented CLI exit code.
///
/// `ErrorCategory::SchemaValidation` is unreachable from this binary —
/// `clap` rejects malformed input before the business path is entered,
/// so a `SchemaValidation` here indicates a programming error.
pub fn exit_code(cat: ErrorCategory) -> i32 {
    match cat {
        ErrorCategory::InvalidIdentifier => 2,
        ErrorCategory::MissingCredentials => 3,
        ErrorCategory::ProfileNotAccessible => 4,
        ErrorCategory::UpstreamRateLimit => 5,
        ErrorCategory::UpstreamFailure => 6,
        ErrorCategory::NetworkFailure => 7,
        ErrorCategory::MalformedUpstream => 8,
        ErrorCategory::SchemaValidation => unreachable!(
            "SchemaValidation is only reachable from the MCP adapter; CLI parses args via clap"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_matches_cli_contract() {
        assert_eq!(exit_code(ErrorCategory::InvalidIdentifier), 2);
        assert_eq!(exit_code(ErrorCategory::MissingCredentials), 3);
        assert_eq!(exit_code(ErrorCategory::ProfileNotAccessible), 4);
        assert_eq!(exit_code(ErrorCategory::UpstreamRateLimit), 5);
        assert_eq!(exit_code(ErrorCategory::UpstreamFailure), 6);
        assert_eq!(exit_code(ErrorCategory::NetworkFailure), 7);
        assert_eq!(exit_code(ErrorCategory::MalformedUpstream), 8);
    }
}
