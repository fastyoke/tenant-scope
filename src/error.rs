//! Error type for tenant-scope.

/// Errors produced while building or executing a tenant-scoped query.
#[derive(Debug)]
pub enum TenantScopeError {
    /// A table or column identifier failed the identifier pattern
    /// (`^[A-Za-z_][A-Za-z0-9_]*$`). Identifiers cannot be parameterized,
    /// so this is the injection guard for the one place values are inlined.
    InvalidIdentifier(String),
    /// An `INSERT` or `UPDATE` was built with no columns set.
    NoColumns,
    /// A builder was constructed with an empty table name.
    EmptyTable,
    /// `col(..).r#in([])` was called with an empty list.
    EmptyInList,
    /// A scoped `INSERT`/`UPDATE` tried to set the tenant column itself.
    /// The scope is the sole authority on that column's value.
    ReservedTenantColumn(String),
    /// A batch `INSERT` row has a different column set than the first row.
    InconsistentBatchColumns(String),
    /// An error surfaced by the underlying sqlx execution.
    Sqlx(sqlx::Error),
}

impl std::fmt::Display for TenantScopeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidIdentifier(s) => {
                write!(f, "invalid SQL identifier: {s:?}")
            }
            Self::NoColumns => write!(f, "no columns set on INSERT/UPDATE"),
            Self::EmptyTable => write!(f, "empty table name"),
            Self::EmptyInList => write!(f, "IN list is empty"),
            Self::ReservedTenantColumn(c) => write!(
                f,
                "column {c:?} is the tenant column and is owned by the scope; \
                 do not set it explicitly"
            ),
            Self::InconsistentBatchColumns(c) => write!(
                f,
                "batch INSERT row has an inconsistent column set (offending column {c:?}); \
                 every row must set the same columns as the first row"
            ),
            Self::Sqlx(e) => write!(f, "sqlx error: {e}"),
        }
    }
}

impl std::error::Error for TenantScopeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Sqlx(e) => Some(e),
            _ => None,
        }
    }
}

impl From<sqlx::Error> for TenantScopeError {
    fn from(e: sqlx::Error) -> Self {
        Self::Sqlx(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_is_human_readable() {
        let e = TenantScopeError::InvalidIdentifier("no-hyphens".into());
        assert!(e.to_string().contains("no-hyphens"));
        let e = TenantScopeError::ReservedTenantColumn("tenant_id".into());
        assert!(e.to_string().contains("tenant_id"));
    }

    #[test]
    fn is_std_error() {
        fn assert_error<E: std::error::Error>() {}
        assert_error::<TenantScopeError>();
    }
}
