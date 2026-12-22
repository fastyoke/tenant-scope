//! INSERT builder.

use crate::builder::Scope;
use crate::error::TenantScopeError;
use crate::ident::validate_ident;
use crate::value::{bind_query, push_value, SqlValue};

/// A tenant-scoped `INSERT` builder.
pub struct Insert {
    scope: Scope,
    table: String,
    rows: Vec<Vec<(String, SqlValue)>>,
    current: Vec<(String, SqlValue)>,
}

impl Insert {
    pub(crate) fn new(scope: Scope, table: String) -> Self {
        Self {
            scope,
            table,
            rows: Vec::new(),
            current: Vec::new(),
        }
    }

    /// Set a column on the "current" (single) row being built. Combine with
    /// repeated calls to build up one row; use [`rows`](Self::rows) instead
    /// for an explicit multi-row batch insert.
    pub fn set(mut self, column: impl Into<String>, value: impl Into<SqlValue>) -> Self {
        self.current.push((column.into(), value.into()));
        self
    }

    /// Replace the entire row batch with an explicit set of rows. Column
    /// order is taken from the *first* row (standard multi-row `VALUES`
    /// shape — every row must supply the same columns in the same order).
    pub fn rows<C, R>(mut self, rows: impl IntoIterator<Item = R>) -> Self
    where
        C: Into<String>,
        R: IntoIterator<Item = (C, SqlValue)>,
    {
        self.rows = rows
            .into_iter()
            .map(|row| row.into_iter().map(|(c, v)| (c.into(), v)).collect())
            .collect();
        self
    }

    /// Lower into an owned SQL string (with dialect-correct placeholders)
    /// plus the ordered list of values to bind against it. See
    /// `Select::lower` for why this doesn't use `QueryBuilder::build*`
    /// directly.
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

        let mut rows = self.rows.clone();
        if !self.current.is_empty() {
            rows.push(self.current.clone());
        }

        if rows.is_empty() || rows.iter().all(|r| r.is_empty()) {
            return Err(TenantScopeError::NoColumns);
        }

        let tenant = match &self.scope {
            Scope::Scoped { column, value } => Some((column.as_str(), value)),
            #[cfg(feature = "escape-hatch")]
            Scope::Unscoped => None,
        };

        if let Some((tcol, _)) = tenant {
            for row in &rows {
                if row.iter().any(|(c, _)| c.eq_ignore_ascii_case(tcol)) {
                    return Err(TenantScopeError::ReservedTenantColumn(tcol.to_string()));
                }
            }
        }

        for (c, _) in &rows[0] {
            validate_ident(c)?;
        }

        if let Some((tcol, _)) = tenant {
            validate_ident(tcol)?;
        }

        // Canonical column order/set, taken from the first row. Every other
        // row's values are bound by looking up each name in `data_cols` —
        // NOT by that row's own iteration order — so a row that lists the
        // same columns in a different order still binds correctly, and a
        // row with a mismatched column set is rejected instead of silently
        // corrupting the insert.
        let data_cols: Vec<&str> = rows[0].iter().map(|(c, _)| c.as_str()).collect();

        let mut col_names: Vec<&str> = Vec::new();
        if let Some((tcol, _)) = tenant {
            col_names.push(tcol);
        }
        col_names.extend(data_cols.iter().copied());

        let mut qb = sqlx::QueryBuilder::<DB>::new("INSERT INTO ");
        let mut binds: Vec<SqlValue> = Vec::new();
        qb.push(&self.table);
        qb.push(" (");
        qb.push(col_names.join(", "));
        qb.push(") VALUES ");

        for (i, row) in rows.iter().enumerate() {
            if i > 0 {
                qb.push(", ");
            }

            if row.len() != data_cols.len() {
                let offending = row
                    .iter()
                    .map(|(c, _)| c.as_str())
                    .find(|c| !data_cols.iter().any(|dc| dc == c))
                    .map(|s| s.to_string())
                    .or_else(|| {
                        data_cols
                            .iter()
                            .copied()
                            .find(|dc| !row.iter().any(|(rc, _)| rc.as_str() == *dc))
                            .map(|s| s.to_string())
                    })
                    .unwrap_or_else(|| data_cols[0].to_string());
                return Err(TenantScopeError::InconsistentBatchColumns(offending));
            }

            qb.push("(");
            let mut first = true;
            if let Some((_, tval)) = tenant {
                push_value(&mut qb, tval.clone());
                binds.push(tval.clone());
                first = false;
            }
            for col in &data_cols {
                let Some((_, v)) = row.iter().find(|(c, _)| c.as_str() == *col) else {
                    return Err(TenantScopeError::InconsistentBatchColumns(
                        (*col).to_string(),
                    ));
                };
                if !first {
                    qb.push(", ");
                }
                first = false;
                push_value(&mut qb, v.clone());
                binds.push(v.clone());
            }
            qb.push(")");
        }

        Ok((qb.into_sql(), binds))
    }

    /// Execute the `INSERT`.
    pub async fn execute<'e, DB>(
        self,
        executor: impl sqlx::Executor<'e, Database = DB>,
    ) -> Result<DB::QueryResult, TenantScopeError>
    where
        DB: sqlx::Database,
        for<'a> i64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> f64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> bool: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> String: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> Vec<u8>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> Option<i64>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
        for<'a> <DB as sqlx::Database>::Arguments<'a>: Default + sqlx::IntoArguments<'a, DB>,
    {
        let (sql, binds) = self.lower::<DB>()?;
        let mut query = sqlx::query::<DB>(&sql);
        for v in binds {
            query = bind_query(query, v);
        }
        let res = query.execute(executor).await?;
        Ok(res)
    }
}

#[cfg(test)]
mod tests {
    use crate::scope::TenantScope;
    use sqlx::sqlite::SqlitePoolOptions;
    use sqlx::Row;

    async fn pool() -> sqlx::SqlitePool {
        let p = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE jobs (tenant_id INTEGER, id INTEGER, state TEXT)")
            .execute(&p)
            .await
            .unwrap();
        p
    }

    #[test]
    fn renders_expected_sql() {
        let (sql, _binds) = TenantScope::new(7_i64)
            .insert("jobs")
            .set("id", 1_i64)
            .set("state", "open")
            .lower::<sqlx::Sqlite>()
            .unwrap();
        assert_eq!(
            sql,
            "INSERT INTO jobs (tenant_id, id, state) VALUES (?, ?, ?)"
        );
    }

    #[tokio::test]
    async fn insert_stamps_tenant_value() {
        let p = pool().await;
        TenantScope::new(7_i64)
            .insert("jobs")
            .set("id", 1_i64)
            .set("state", "open")
            .execute::<sqlx::Sqlite>(&p)
            .await
            .unwrap();

        let row = sqlx::query("SELECT tenant_id, id, state FROM jobs")
            .fetch_one(&p)
            .await
            .unwrap();
        assert_eq!(row.get::<i64, _>("tenant_id"), 7);
        assert_eq!(row.get::<i64, _>("id"), 1);
        assert_eq!(row.get::<String, _>("state"), "open");
    }

    #[tokio::test]
    async fn setting_tenant_column_is_rejected() {
        let p = pool().await;
        let err = TenantScope::new(7_i64)
            .insert("jobs")
            .set("tenant_id", 9_i64)
            .set("id", 1_i64)
            .execute::<sqlx::Sqlite>(&p)
            .await;
        assert!(matches!(
            err,
            Err(crate::TenantScopeError::ReservedTenantColumn(_))
        ));
    }

    #[tokio::test]
    async fn empty_insert_is_rejected() {
        let p = pool().await;
        let err = TenantScope::new(7_i64)
            .insert("jobs")
            .execute::<sqlx::Sqlite>(&p)
            .await;
        assert!(matches!(err, Err(crate::TenantScopeError::NoColumns)));
    }

    #[tokio::test]
    async fn batch_insert_stamps_every_row() {
        let p = pool().await;
        TenantScope::new(7_i64)
            .insert("jobs")
            .rows([
                vec![("id", 1_i64.into()), ("state", "open".into())],
                vec![("id", 2_i64.into()), ("state", "shut".into())],
            ])
            .execute::<sqlx::Sqlite>(&p)
            .await
            .unwrap();
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jobs WHERE tenant_id = 7")
            .fetch_one(&p)
            .await
            .unwrap();
        assert_eq!(n, 2);
    }

    #[tokio::test]
    async fn setting_tenant_column_case_variant_is_rejected() {
        let p = pool().await;
        let err = TenantScope::new(7_i64)
            .insert("jobs")
            .set("TENANT_ID", 9_i64)
            .set("id", 1_i64)
            .execute::<sqlx::Sqlite>(&p)
            .await;
        assert!(matches!(
            err,
            Err(crate::TenantScopeError::ReservedTenantColumn(_))
        ));
    }

    #[tokio::test]
    async fn unvalidated_tenant_column_is_rejected() {
        let p = pool().await;
        let err = TenantScope::with_column("tenant_id, id) VALUES (1,1) --", 5_i64)
            .insert("jobs")
            .set("state", "x")
            .execute::<sqlx::Sqlite>(&p)
            .await;
        assert!(matches!(
            err,
            Err(crate::TenantScopeError::InvalidIdentifier(_))
        ));
    }

    #[tokio::test]
    async fn batch_rows_bind_by_column_name_not_position() {
        let p = pool().await;
        // Second row lists columns in the OPPOSITE order; values must still
        // land in the right columns.
        TenantScope::new(7_i64)
            .insert("jobs")
            .rows([
                vec![("id", 1_i64.into()), ("state", "open".into())],
                vec![("state", "shut".into()), ("id", 2_i64.into())],
            ])
            .execute::<sqlx::Sqlite>(&p)
            .await
            .unwrap();
        let s1: String = sqlx::query_scalar("SELECT state FROM jobs WHERE id=1 AND tenant_id=7")
            .fetch_one(&p)
            .await
            .unwrap();
        let s2: String = sqlx::query_scalar("SELECT state FROM jobs WHERE id=2 AND tenant_id=7")
            .fetch_one(&p)
            .await
            .unwrap();
        assert_eq!(s1, "open");
        assert_eq!(s2, "shut");
    }

    #[tokio::test]
    async fn batch_rows_with_mismatched_columns_are_rejected() {
        let p = pool().await;
        let err = TenantScope::new(7_i64)
            .insert("jobs")
            .rows([
                vec![("id", 1_i64.into()), ("state", "open".into())],
                vec![("id", 2_i64.into())], // missing "state"
            ])
            .execute::<sqlx::Sqlite>(&p)
            .await;
        assert!(matches!(
            err,
            Err(crate::TenantScopeError::InconsistentBatchColumns(_))
        ));
    }
}
