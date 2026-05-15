//! Steam Web API credential wrapper.
//!
//! `ApiCredential` is a non-printing wrapper around the Steam Web API
//! key. The raw key is exposed only via the crate-private
//! `as_query_param()` accessor used by the HTTP layer when building
//! the request URL. `Debug` and `Display` always print `***`, so the
//! key cannot leak into a log line or trace span by accident.

use std::fmt;

use crate::error::ErrorCategory;

const REDACTED: &str = "***";

/// Opaque wrapper around the `STEAM_API_KEY` value.
#[derive(Clone)]
pub struct ApiCredential {
    key: String,
}

impl ApiCredential {
    /// Read the named env var. Returns `MissingCredentials` when the
    /// variable is unset, empty, or whitespace-only (data-model.md
    /// §ApiCredential).
    pub fn from_env(var: &str) -> Result<Self, ErrorCategory> {
        match std::env::var(var) {
            Ok(value) if !value.trim().is_empty() => Ok(Self { key: value }),
            _ => Err(ErrorCategory::MissingCredentials),
        }
    }

    /// Crate-private accessor used only by the HTTP layer when
    /// building the request URL. Callers outside `steam-core` cannot
    /// reach this method.
    pub(crate) fn as_query_param(&self) -> &str {
        &self.key
    }
}

impl fmt::Debug for ApiCredential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

impl fmt::Display for ApiCredential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn unique_var() -> String {
        format!("STEAM_TEST_KEY_{}", Uuid::new_v4().simple())
    }

    #[test]
    fn unset_env_returns_missing_credentials() {
        let var = unique_var();
        std::env::remove_var(&var);
        let err = ApiCredential::from_env(&var).unwrap_err();
        assert_eq!(err, ErrorCategory::MissingCredentials);
    }

    #[test]
    fn empty_env_returns_missing_credentials() {
        let var = unique_var();
        std::env::set_var(&var, "");
        let err = ApiCredential::from_env(&var).unwrap_err();
        assert_eq!(err, ErrorCategory::MissingCredentials);
        std::env::remove_var(&var);
    }

    #[test]
    fn whitespace_only_env_returns_missing_credentials() {
        let var = unique_var();
        std::env::set_var(&var, "   \t  ");
        let err = ApiCredential::from_env(&var).unwrap_err();
        assert_eq!(err, ErrorCategory::MissingCredentials);
        std::env::remove_var(&var);
    }

    #[test]
    fn set_env_returns_credential() {
        let var = unique_var();
        std::env::set_var(&var, "ABC123DEADBEEF");
        let cred = ApiCredential::from_env(&var).unwrap();
        assert_eq!(cred.as_query_param(), "ABC123DEADBEEF");
        std::env::remove_var(&var);
    }

    #[test]
    fn debug_and_display_redact_key() {
        let var = unique_var();
        std::env::set_var(&var, "ABC123DEADBEEF");
        let cred = ApiCredential::from_env(&var).unwrap();
        assert_eq!(format!("{:?}", cred), "***");
        assert_eq!(format!("{}", cred), "***");
        std::env::remove_var(&var);
    }
}
