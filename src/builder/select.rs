//! SELECT builder.

use crate::builder::Scope;

/// A tenant-scoped `SELECT` builder.
pub struct Select {
    // fleshed out in a later builder task
    #[allow(dead_code)]
    pub(crate) scope: Scope,
    #[allow(dead_code)]
    pub(crate) table: String,
}

impl Select {
    pub(crate) fn new(scope: Scope, table: String) -> Self {
        Self { scope, table }
    }

    #[cfg(test)]
    pub(crate) fn table_name(&self) -> &str {
        &self.table
    }

    #[cfg(all(test, feature = "escape-hatch"))]
    pub(crate) fn is_unscoped(&self) -> bool {
        matches!(self.scope, Scope::Unscoped)
    }
}
