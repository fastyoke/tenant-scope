//! Query builders.

mod delete;
mod insert;
mod select;
mod update;

pub use delete::Delete;
pub use insert::Insert;
pub use select::Select;
pub use update::Update;

use crate::value::SqlValue;

/// Internal tenant context threaded into every builder. `Scoped` injects the
/// tenant predicate / bind; `Unscoped` suppresses it (escape hatch only).
#[derive(Debug, Clone)]
pub(crate) enum Scope {
    // fleshed out in a later builder task
    #[allow(dead_code)]
    Scoped { column: String, value: SqlValue },
    #[cfg(feature = "escape-hatch")]
    Unscoped,
}
