//! DELETE builder.

use crate::builder::Scope;

/// A tenant-scoped `DELETE` builder.
pub struct Delete {
    // fleshed out in a later builder task
    #[allow(dead_code)]
    pub(crate) scope: Scope,
    #[allow(dead_code)]
    pub(crate) table: String,
}

impl Delete {
    pub(crate) fn new(scope: Scope, table: String) -> Self {
        Self { scope, table }
    }
}
