//! UPDATE builder.

use crate::builder::Scope;

/// A tenant-scoped `UPDATE` builder.
pub struct Update {
    // fleshed out in a later builder task
    #[allow(dead_code)]
    pub(crate) scope: Scope,
    #[allow(dead_code)]
    pub(crate) table: String,
}

impl Update {
    pub(crate) fn new(scope: Scope, table: String) -> Self {
        Self { scope, table }
    }
}
