//! Tenant scope entry points.

use crate::builder::Scope;
use crate::builder::{Delete, Insert, Select, Update};
use crate::value::SqlValue;

/// A tenant scope. Build queries from it and the tenant predicate is injected
/// automatically. Construct one per request from the caller-resolved tenant
/// identity.
#[derive(Debug, Clone)]
pub struct TenantScope {
    scope: Scope,
}

impl TenantScope {
    /// New scope with the default tenant column name `"tenant_id"`.
    pub fn new(value: impl Into<SqlValue>) -> Self {
        Self::with_column("tenant_id", value)
    }

    /// New scope with an explicit tenant column name (e.g. `"org_id"`).
    pub fn with_column(column: impl Into<String>, value: impl Into<SqlValue>) -> Self {
        Self {
            scope: Scope::Scoped {
                column: column.into(),
                value: value.into(),
            },
        }
    }

    /// The unscoped, cross-tenant escape hatch. Builders from this scope emit
    /// NO tenant predicate. `grep -rn unscoped_cross_tenant` lists every
    /// cross-tenant call site — the living allowlist.
    #[cfg(feature = "escape-hatch")]
    pub fn unscoped_cross_tenant() -> Self {
        Self {
            scope: Scope::Unscoped,
        }
    }

    /// The tenant column name (or `"tenant_id"` fallback for the unscoped
    /// scope, which never emits it).
    // fleshed out in a later builder task (used only by tests until then)
    #[allow(dead_code)]
    pub(crate) fn column(&self) -> &str {
        match &self.scope {
            Scope::Scoped { column, .. } => column,
            #[cfg(feature = "escape-hatch")]
            Scope::Unscoped => "tenant_id",
        }
    }

    pub fn select(&self, table: impl Into<String>) -> Select {
        Select::new(self.scope.clone(), table.into())
    }
    pub fn insert(&self, table: impl Into<String>) -> Insert {
        Insert::new(self.scope.clone(), table.into())
    }
    pub fn update(&self, table: impl Into<String>) -> Update {
        Update::new(self.scope.clone(), table.into())
    }
    pub fn delete(&self, table: impl Into<String>) -> Delete {
        Delete::new(self.scope.clone(), table.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_defaults_column_to_tenant_id() {
        let s = TenantScope::new(42_i64);
        assert_eq!(s.column(), "tenant_id");
    }

    #[test]
    fn with_column_overrides() {
        let s = TenantScope::with_column("org_id", "acme");
        assert_eq!(s.column(), "org_id");
    }

    #[test]
    fn select_carries_table() {
        let s = TenantScope::new(1_i64);
        let sel = s.select("jobs");
        assert_eq!(sel.table_name(), "jobs");
    }

    #[cfg(feature = "escape-hatch")]
    #[test]
    fn unscoped_builds_unscoped_select() {
        let sel = TenantScope::unscoped_cross_tenant().select("jobs");
        assert!(sel.is_unscoped());
    }
}
