//! SELECT builder.

use crate::builder::Scope;
use crate::error::TenantScopeError;
use crate::ident::validate_ident;
use crate::order::Order;
use crate::predicate::Predicate;
use crate::value::{bind_query_as, push_value, SqlValue};

/// A tenant-scoped `SELECT` builder.
pub struct Select {
    scope: Scope,
    table: String,
    columns: Vec<String>, // empty => SELECT *
    filters: Vec<Predicate>,
    order: Vec<(String, Order)>,
    limit: Option<i64>,
    offset: Option<i64>,
}

impl Select {
    pub(crate) fn new(scope: Scope, table: String) -> Self {
        Self {
            scope,
            table,
            columns: Vec::new(),
            filters: Vec::new(),
            order: Vec::new(),
            limit: None,
            offset: None,
        }
    }

    /// Explicit projection. Without this (or with `.all()`), emits `SELECT *`.
    pub fn columns<C: Into<String>>(mut self, cols: impl IntoIterator<Item = C>) -> Self {
        self.columns = cols.into_iter().map(Into::into).collect();
        self
    }

    /// Explicit `SELECT *`.
    pub fn all(mut self) -> Self {
        self.columns.clear();
        self
    }

    /// Add a predicate. Repeated calls AND together.
    pub fn filter(mut self, pred: Predicate) -> Self {
        self.filters.push(pred);
        self
    }

    /// Add an `ORDER BY col DIR`. Repeatable.
    pub fn order_by(mut self, column: impl Into<String>, dir: Order) -> Self {
        self.order.push((column.into(), dir));
        self
    }

    pub fn limit(mut self, n: i64) -> Self {
        self.limit = Some(n);
        self
    }

    pub fn offset(mut self, n: i64) -> Self {
        self.offset = Some(n);
        self
    }

    // Test-only accessors preserved from the Task 7 shell (scope.rs tests
    // depend on them — do NOT drop).
    #[cfg(test)]
    pub(crate) fn table_name(&self) -> &str {
        &self.table
    }

    #[cfg(all(test, feature = "escape-hatch"))]
    pub(crate) fn is_unscoped(&self) -> bool {
        matches!(self.scope, Scope::Unscoped)
    }

    /// Lower into an owned SQL string (with dialect-correct placeholders) plus
    /// the ordered list of values to bind against it.
    ///
    /// This does NOT use `QueryBuilder::build`/`build_query_as` to produce the
    /// executable query directly: `QueryBuilder<'args, DB>::build_query_as`
    /// ties its returned `QueryAs`'s borrow to the exact `'args` on the
    /// builder (via `DB::Arguments<'args>`, effectively invariant for a
    /// *generic* `DB`), which makes it impossible for the borrow to survive
    /// an `.await` in a function generic over `DB` — the borrow checker
    /// rejects it even though the identical code monomorphized for a concrete
    /// `DB` (e.g. `sqlx::Sqlite`) compiles fine. Instead, a throwaway
    /// `QueryBuilder` is used only to render dialect-correct placeholder text
    /// via `push_bind`, then discarded via `.into_sql()` (which takes `self`
    /// by value, sidestepping the invariant-borrow problem entirely). The
    /// real values are collected in lockstep into `binds` and bound later
    /// via `bind_query_as` against a fresh `sqlx::query_as::<DB, T>(&sql)`.
    fn lower<DB>(&self) -> Result<(String, Vec<SqlValue>), TenantScopeError>
    where
        DB: sqlx::Database,
        for<'a> i64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> f64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> bool: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> String: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> Vec<u8>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> Option<i64>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> <DB as sqlx::Database>::Arguments<'a>: Default,
    {
        if self.table.is_empty() {
            return Err(TenantScopeError::EmptyTable);
        }
        validate_ident(&self.table)?;
        for c in &self.columns {
            validate_ident(c)?;
        }
        for (c, _) in &self.order {
            validate_ident(c)?;
        }

        let mut qb = sqlx::QueryBuilder::<DB>::new("SELECT ");
        let mut binds: Vec<SqlValue> = Vec::new();

        if self.columns.is_empty() {
            qb.push("*");
        } else {
            qb.push(self.columns.join(", "));
        }
        qb.push(" FROM ");
        qb.push(&self.table);
        push_where(&mut qb, &mut binds, &self.scope, &self.filters)?;
        if !self.order.is_empty() {
            qb.push(" ORDER BY ");
            let rendered: Vec<String> = self
                .order
                .iter()
                .map(|(c, d)| format!("{c} {}", d.as_sql()))
                .collect();
            qb.push(rendered.join(", "));
        }
        if let Some(n) = self.limit {
            qb.push(" LIMIT ");
            qb.push_bind(n);
            binds.push(SqlValue::Int(n));
        }
        if let Some(n) = self.offset {
            qb.push(" OFFSET ");
            qb.push_bind(n);
            binds.push(SqlValue::Int(n));
        }
        Ok((qb.into_sql(), binds))
    }

    /// Fetch all rows as `T`.
    pub async fn fetch_all<'e, DB, T>(
        self,
        executor: impl sqlx::Executor<'e, Database = DB>,
    ) -> Result<Vec<T>, TenantScopeError>
    where
        DB: sqlx::Database,
        for<'a> i64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> f64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> bool: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> String: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> Vec<u8>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> Option<i64>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> <DB as sqlx::Database>::Arguments<'a>: Default + sqlx::IntoArguments<'a, DB>,
        T: for<'r> sqlx::FromRow<'r, DB::Row> + Send + Unpin,
    {
        let (sql, binds) = self.lower::<DB>()?;
        let mut query = sqlx::query_as::<DB, T>(&sql);
        for v in binds {
            query = bind_query_as(query, v);
        }
        let rows = query.fetch_all(executor).await?;
        Ok(rows)
    }

    /// Fetch exactly one row as `T`.
    pub async fn fetch_one<'e, DB, T>(
        self,
        executor: impl sqlx::Executor<'e, Database = DB>,
    ) -> Result<T, TenantScopeError>
    where
        DB: sqlx::Database,
        for<'a> i64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> f64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> bool: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> String: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> Vec<u8>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> Option<i64>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> <DB as sqlx::Database>::Arguments<'a>: Default + sqlx::IntoArguments<'a, DB>,
        T: for<'r> sqlx::FromRow<'r, DB::Row> + Send + Unpin,
    {
        let (sql, binds) = self.lower::<DB>()?;
        let mut query = sqlx::query_as::<DB, T>(&sql);
        for v in binds {
            query = bind_query_as(query, v);
        }
        let row = query.fetch_one(executor).await?;
        Ok(row)
    }

    /// Fetch an optional row as `T`.
    pub async fn fetch_optional<'e, DB, T>(
        self,
        executor: impl sqlx::Executor<'e, Database = DB>,
    ) -> Result<Option<T>, TenantScopeError>
    where
        DB: sqlx::Database,
        for<'a> i64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> f64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> bool: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> String: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> Vec<u8>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> Option<i64>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> <DB as sqlx::Database>::Arguments<'a>: Default + sqlx::IntoArguments<'a, DB>,
        T: for<'r> sqlx::FromRow<'r, DB::Row> + Send + Unpin,
    {
        let (sql, binds) = self.lower::<DB>()?;
        let mut query = sqlx::query_as::<DB, T>(&sql);
        for v in binds {
            query = bind_query_as(query, v);
        }
        let row = query.fetch_optional(executor).await?;
        Ok(row)
    }

    /// `SELECT COUNT(*)` with the same scope + filters.
    pub async fn count<'e, DB>(
        self,
        executor: impl sqlx::Executor<'e, Database = DB>,
    ) -> Result<i64, TenantScopeError>
    where
        DB: sqlx::Database,
        for<'a> i64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> f64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> bool: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> String: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> Vec<u8>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> Option<i64>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> <DB as sqlx::Database>::Arguments<'a>: Default + sqlx::IntoArguments<'a, DB>,
        for<'r> i64: sqlx::Decode<'r, DB> + sqlx::Type<DB>,
        usize: sqlx::ColumnIndex<DB::Row>,
    {
        if self.table.is_empty() {
            return Err(TenantScopeError::EmptyTable);
        }
        validate_ident(&self.table)?;

        let mut qb = sqlx::QueryBuilder::<DB>::new("SELECT COUNT(*) FROM ");
        let mut binds: Vec<SqlValue> = Vec::new();
        qb.push(&self.table);
        push_where(&mut qb, &mut binds, &self.scope, &self.filters)?;
        let sql = qb.into_sql();

        let mut query = sqlx::query_as::<DB, (i64,)>(&sql);
        for v in binds {
            query = bind_query_as(query, v);
        }
        let count: (i64,) = query.fetch_one(executor).await?;
        Ok(count.0)
    }
}

/// Render a `WHERE` clause into a throwaway `QueryBuilder` (for correctly
/// dialect-formatted placeholder text) while collecting the same values, in
/// the same order, into `binds` for later real binding via `bind_query_as`.
/// Tenant predicate first (unless unscoped), then the accumulated filters,
/// all AND-ed. Shared by SELECT/UPDATE/DELETE.
pub(crate) fn push_where<'q, DB>(
    qb: &mut sqlx::QueryBuilder<'q, DB>,
    binds: &mut Vec<SqlValue>,
    scope: &Scope,
    filters: &[Predicate],
) -> Result<(), TenantScopeError>
where
    DB: sqlx::Database,
    for<'a> i64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> f64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> bool: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> String: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> Vec<u8>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> Option<i64>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
{
    let mut wrote_where = match scope {
        Scope::Scoped { column, value } => {
            validate_ident(column)?;
            qb.push(" WHERE ");
            qb.push(column);
            qb.push(" = ");
            push_value(qb, value.clone());
            binds.push(value.clone());
            true
        }
        #[cfg(feature = "escape-hatch")]
        Scope::Unscoped => false,
    };

    for pred in filters {
        if wrote_where {
            qb.push(" AND ");
        } else {
            qb.push(" WHERE ");
            wrote_where = true;
        }
        push_predicate(qb, binds, pred)?;
    }
    Ok(())
}

fn push_predicate<'q, DB>(
    qb: &mut sqlx::QueryBuilder<'q, DB>,
    binds: &mut Vec<SqlValue>,
    pred: &Predicate,
) -> Result<(), TenantScopeError>
where
    DB: sqlx::Database,
    for<'a> i64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> f64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> bool: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> String: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> Vec<u8>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> Option<i64>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
{
    use crate::predicate::{Op, Predicate as P};
    match pred {
        P::Leaf {
            column,
            op,
            operands,
        } => {
            validate_ident(column)?;
            qb.push(column);
            match op {
                Op::IsNull => {
                    qb.push(" IS NULL");
                }
                Op::IsNotNull => {
                    qb.push(" IS NOT NULL");
                }
                Op::In => {
                    if operands.is_empty() {
                        return Err(TenantScopeError::EmptyInList);
                    }
                    qb.push(" IN (");
                    for (i, v) in operands.iter().enumerate() {
                        if i > 0 {
                            qb.push(", ");
                        }
                        push_value(qb, v.clone());
                        binds.push(v.clone());
                    }
                    qb.push(")");
                }
                other => {
                    qb.push(format!(" {} ", other.as_sql()));
                    push_value(qb, operands[0].clone());
                    binds.push(operands[0].clone());
                }
            }
        }
        P::Or(children) => {
            qb.push("(");
            for (i, child) in children.iter().enumerate() {
                if i > 0 {
                    qb.push(" OR ");
                }
                push_predicate(qb, binds, child)?;
            }
            qb.push(")");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::predicate::col;
    use crate::scope::TenantScope;
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn scoped_select_returns_only_matching_tenant() {
        let pool = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE jobs (tenant_id INTEGER, id INTEGER, state TEXT)")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO jobs VALUES (1, 10, 'open'), (2, 20, 'open')")
            .execute(&pool)
            .await
            .unwrap();

        #[derive(sqlx::FromRow, Debug, PartialEq)]
        struct Job {
            id: i64,
            state: String,
        }

        let rows: Vec<Job> = TenantScope::new(1_i64)
            .select("jobs")
            .columns(["id", "state"])
            .filter(col("state").eq("open"))
            .fetch_all::<sqlx::Sqlite, Job>(&pool)
            .await
            .unwrap();

        assert_eq!(
            rows,
            vec![Job {
                id: 10,
                state: "open".into()
            }]
        );
    }

    #[tokio::test]
    async fn count_is_scoped() {
        let pool = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE jobs (tenant_id INTEGER, id INTEGER)")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO jobs VALUES (1,1),(1,2),(2,3)")
            .execute(&pool)
            .await
            .unwrap();

        let n = TenantScope::new(1_i64)
            .select("jobs")
            .count::<sqlx::Sqlite>(&pool)
            .await
            .unwrap();
        assert_eq!(n, 2);
    }

    #[test]
    fn renders_expected_sql() {
        let (sql, _binds) = TenantScope::new(1_i64)
            .select("jobs")
            .columns(["id", "state"])
            .filter(col("state").eq("open"))
            .lower::<sqlx::Sqlite>()
            .unwrap();
        assert_eq!(
            sql,
            "SELECT id, state FROM jobs WHERE tenant_id = ? AND state = ?"
        );
    }

    #[cfg(feature = "escape-hatch")]
    #[test]
    fn unscoped_renders_no_tenant_predicate() {
        let (sql, _binds) = TenantScope::unscoped_cross_tenant()
            .select("jobs")
            .columns(["id"])
            .filter(col("state").eq("open"))
            .lower::<sqlx::Sqlite>()
            .unwrap();
        assert_eq!(sql, "SELECT id FROM jobs WHERE state = ?");
    }

    #[tokio::test]
    async fn invalid_table_is_rejected() {
        let pool = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();
        #[derive(sqlx::FromRow)]
        struct Rec {
            #[allow(dead_code)]
            id: i64,
        }
        let err = TenantScope::new(1_i64)
            .select("jobs; DROP TABLE jobs")
            .columns(["id"])
            .fetch_all::<sqlx::Sqlite, Rec>(&pool)
            .await;
        assert!(matches!(
            err,
            Err(crate::TenantScopeError::InvalidIdentifier(_))
        ));
    }
}
