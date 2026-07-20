//! DELETE builder.

use crate::builder::select::push_where;
use crate::builder::Scope;
use crate::error::TenantScopeError;
use crate::ident::validate_ident;
use crate::predicate::Predicate;
use crate::value::{bind_query, SqlValue};

/// A tenant-scoped `DELETE` builder.
pub struct Delete {
    scope: Scope,
    table: String,
    filters: Vec<Predicate>,
}

impl Delete {
    pub(crate) fn new(scope: Scope, table: String) -> Self {
        Self {
            scope,
            table,
            filters: Vec::new(),
        }
    }

    /// Add a predicate. Repeated calls AND together.
    pub fn filter(mut self, pred: Predicate) -> Self {
        self.filters.push(pred);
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

        let mut qb = sqlx::QueryBuilder::<DB>::new("DELETE FROM ");
        let mut binds: Vec<SqlValue> = Vec::new();
        qb.push(&self.table);
        push_where(&mut qb, &mut binds, &self.scope, &self.filters)?;

        Ok((qb.into_sql(), binds))
    }

    /// Execute the `DELETE`.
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
    use crate::predicate::col;
    use crate::scope::TenantScope;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn seeded() -> sqlx::SqlitePool {
        let p = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE jobs (tenant_id INTEGER, id INTEGER)")
            .execute(&p)
            .await
            .unwrap();
        sqlx::query("INSERT INTO jobs VALUES (1,10),(2,10)")
            .execute(&p)
            .await
            .unwrap();
        p
    }

    #[test]
    fn renders_expected_sql() {
        let (sql, _binds) = TenantScope::new(1_i64)
            .delete("jobs")
            .filter(col("id").eq(10_i64))
            .lower::<sqlx::Sqlite>()
            .unwrap();
        assert_eq!(sql, "DELETE FROM jobs WHERE tenant_id = ? AND id = ?");
    }

    #[tokio::test]
    async fn delete_only_removes_scoped_tenant_rows() {
        let p = seeded().await;
        TenantScope::new(1_i64)
            .delete("jobs")
            .filter(col("id").eq(10_i64))
            .execute::<sqlx::Sqlite>(&p)
            .await
            .unwrap();

        let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jobs")
            .fetch_one(&p)
            .await
            .unwrap();
        assert_eq!(remaining, 1); // tenant 2's row survives

        let survivor_tenant: i64 = sqlx::query_scalar("SELECT tenant_id FROM jobs")
            .fetch_one(&p)
            .await
            .unwrap();
        assert_eq!(survivor_tenant, 2);
    }
}
