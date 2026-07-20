//! INSERT builder.

use crate::builder::Scope;

/// A tenant-scoped `INSERT` builder.
pub struct Insert {
    // fleshed out in a later builder task
    #[allow(dead_code)]
    pub(crate) scope: Scope,
    #[allow(dead_code)]
    pub(crate) table: String,
}

impl Insert {
    pub(crate) fn new(scope: Scope, table: String) -> Self {
        Self { scope, table }
    }
}
