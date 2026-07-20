//! Predicate constructors.
#![allow(dead_code)] // consumed by builder lowering in later tasks

use crate::value::SqlValue;

/// Comparison / null / membership operators supported in a `WHERE` clause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Op {
    Eq,
    Ne,
    Lt,
    Lte,
    Gt,
    Gte,
    In,
    IsNull,
    IsNotNull,
}

impl Op {
    /// The infix SQL operator for value-bearing ops. Not used for `In` /
    /// `IsNull` / `IsNotNull`, which render specially during lowering.
    pub(crate) fn as_sql(self) -> &'static str {
        match self {
            Op::Eq => "=",
            Op::Ne => "<>",
            Op::Lt => "<",
            Op::Lte => "<=",
            Op::Gt => ">",
            Op::Gte => ">=",
            Op::In => "IN",
            Op::IsNull => "IS NULL",
            Op::IsNotNull => "IS NOT NULL",
        }
    }
}

/// A `WHERE` predicate: either a leaf comparison or a disjunction of predicates.
// `Op` is intentionally `pub(crate)` (internal lowering detail); the `op`
// field below is `#[doc(hidden)]` and not meant as public construction API,
// so the private-interface leak is allowed deliberately rather than widening
// `Op`'s visibility.
#[allow(private_interfaces)]
#[derive(Debug, Clone)]
pub enum Predicate {
    #[doc(hidden)]
    Leaf {
        column: String,
        op: Op,
        operands: Vec<SqlValue>,
    },
    #[doc(hidden)]
    Or(Vec<Predicate>),
}

/// Start a predicate on a column: `col("state").eq("open")`.
pub fn col(name: impl Into<String>) -> Column {
    Column { name: name.into() }
}

/// A column reference produced by [`col`]. Call a comparison method to finish
/// the predicate.
pub struct Column {
    name: String,
}

impl Column {
    fn cmp(self, op: Op, value: impl Into<SqlValue>) -> Predicate {
        Predicate::Leaf {
            column: self.name,
            op,
            operands: vec![value.into()],
        }
    }

    pub fn eq(self, value: impl Into<SqlValue>) -> Predicate {
        self.cmp(Op::Eq, value)
    }
    pub fn ne(self, value: impl Into<SqlValue>) -> Predicate {
        self.cmp(Op::Ne, value)
    }
    pub fn lt(self, value: impl Into<SqlValue>) -> Predicate {
        self.cmp(Op::Lt, value)
    }
    pub fn lte(self, value: impl Into<SqlValue>) -> Predicate {
        self.cmp(Op::Lte, value)
    }
    pub fn gt(self, value: impl Into<SqlValue>) -> Predicate {
        self.cmp(Op::Gt, value)
    }
    pub fn gte(self, value: impl Into<SqlValue>) -> Predicate {
        self.cmp(Op::Gte, value)
    }

    /// `column IN (?, ?, ...)`. An empty list is rejected at build time with
    /// [`TenantScopeError::EmptyInList`](crate::TenantScopeError::EmptyInList).
    pub fn r#in<V: Into<SqlValue>>(self, values: impl IntoIterator<Item = V>) -> Predicate {
        Predicate::Leaf {
            column: self.name,
            op: Op::In,
            operands: values.into_iter().map(Into::into).collect(),
        }
    }

    pub fn is_null(self) -> Predicate {
        Predicate::Leaf {
            column: self.name,
            op: Op::IsNull,
            operands: Vec::new(),
        }
    }

    pub fn is_not_null(self) -> Predicate {
        Predicate::Leaf {
            column: self.name,
            op: Op::IsNotNull,
            operands: Vec::new(),
        }
    }
}

/// Combine predicates with `OR`: `or([col("a").eq(1), col("b").eq(2)])`.
/// The result is a single predicate that AND-chains into a `WHERE` like any
/// other filter.
pub fn or(preds: impl IntoIterator<Item = Predicate>) -> Predicate {
    Predicate::Or(preds.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::SqlValue;

    #[test]
    fn comparison_ops_capture_column_and_value() {
        let p = col("state").eq("open");
        match p {
            Predicate::Leaf {
                column,
                op,
                operands,
            } => {
                assert_eq!(column, "state");
                assert_eq!(op, Op::Eq);
                assert_eq!(operands, vec![SqlValue::Text("open".into())]);
            }
            _ => panic!("expected leaf"),
        }
    }

    #[test]
    fn in_list_captures_all_operands() {
        let p = col("id").r#in([1_i64, 2, 3]);
        match p {
            Predicate::Leaf { op, operands, .. } => {
                assert_eq!(op, Op::In);
                assert_eq!(operands.len(), 3);
            }
            _ => panic!("expected leaf"),
        }
    }

    #[test]
    fn null_ops_have_no_operands() {
        match col("s").is_null() {
            Predicate::Leaf { op, operands, .. } => {
                assert_eq!(op, Op::IsNull);
                assert!(operands.is_empty());
            }
            _ => panic!("expected leaf"),
        }
    }

    #[test]
    fn or_wraps_children() {
        let p = or([col("a").eq(1_i64), col("b").eq(2_i64)]);
        match p {
            Predicate::Or(children) => assert_eq!(children.len(), 2),
            _ => panic!("expected or"),
        }
    }
}
