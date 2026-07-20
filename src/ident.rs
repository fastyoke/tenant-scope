//! Identifier validation.

use crate::error::TenantScopeError;

/// Validate a table or column identifier against `^[A-Za-z_][A-Za-z0-9_]*$`.
///
/// Identifiers are inlined into SQL (they cannot be bound as parameters), so
/// this conservative allowlist is the injection guard for that surface.
// used by builder lowering in later tasks
#[allow(dead_code)]
pub(crate) fn validate_ident(ident: &str) -> Result<(), TenantScopeError> {
    let mut chars = ident.chars();
    let first_ok = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_');
    let rest_ok = chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    if first_ok && rest_ok {
        Ok(())
    } else {
        Err(TenantScopeError::InvalidIdentifier(ident.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_identifiers() {
        assert!(validate_ident("jobs").is_ok());
        assert!(validate_ident("tenant_id").is_ok());
        assert!(validate_ident("_private").is_ok());
        assert!(validate_ident("Col123").is_ok());
    }

    #[test]
    fn rejects_dangerous_identifiers() {
        for bad in [
            "",
            "1abc",
            "a-b",
            "a b",
            "a;b",
            "a'b",
            "jobs; DROP TABLE x",
            "a.b",
            "*",
        ] {
            assert!(validate_ident(bad).is_err(), "should reject {bad:?}");
        }
    }
}
