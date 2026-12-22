//! UPDATE builder.

use crate::builder::select::push_where;
use crate::builder::Scope;
use crate::error::TenantScopeError;
use crate::ident::validate_ident;
use crate::predicate::Predicate;
use crate::value::{bind_query, push_value, SqlValue};

/// A tenant-scoped `UPDATE` builder.
pub struct Update {
    scope: Scope,
    table: String,
    sets: Vec<(String, SqlValue)>,
    filters: Vec<Predicate>,
}

impl Update {
    pub(crate) fn new(scope: Scope, table: String) -> Self {
        Self {
            scope,
            table,
            sets: Vec::new(),
            filters: Vec::new(),
        }
    }

    /// Set a column to a new value.
    pub fn set(mut self, column: impl Into<String>, value: impl Into<SqlValue>) -> Self {
        self.sets.push((column.into(), value.into()));
        self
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

        if self.sets.is_empty() {
            return Err(TenantScopeError::NoColumns);
        }

        match &self.scope {
            Scope::Scoped { column, .. } => {
                if self
                    .sets
                    .iter()
                    .any(|(c, _)| c.eq_ignore_ascii_case(column))
                {
                    return Err(TenantScopeError::ReservedTenantColumn(column.clone()));
                }
            }
            #[cfg(feature = "escape-hatch")]
            Scope::Unscoped => {}
        }

        for (c, _) in &self.sets {
            validate_ident(c)?;
        }

        let mut qb = sqlx::QueryBuilder::<DB>::new("UPDATE ");
        let mut binds: Vec<SqlValue> = Vec::new();
        qb.push(&self.table);
        qb.push(" SET ");
        for (i, (col, val)) in self.sets.iter().enumerate() {
            if i > 0 {
                qb.push(", ");
            }
            qb.push(col);
            qb.push(" = ");
            push_value(&mut qb, val.clone());
            binds.push(val.clone());
        }
        push_where(&mut qb, &mut binds, &self.scope, &self.filters)?;

        Ok((qb.into_sql(), binds))
    }

    /// Execute the `UPDATE`.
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
        sqlx::query("CREATE TABLE jobs (tenant_id INTEGER, id INTEGER, state TEXT)")
            .execute(&p)
            .await
            .unwrap();
        sqlx::query("INSERT INTO jobs VALUES (1,10,'open'),(2,10,'open')")
            .execute(&p)
            .await
            .unwrap();
        p
    }

    #[test]
    fn renders_expected_sql() {
        let (sql, _binds) = TenantScope::new(1_i64)
            .update("jobs")
            .set("state", "closed")
            .filter(col("id").eq(10_i64))
            .lower::<sqlx::Sqlite>()
            .unwrap();
        assert_eq!(
            sql,
            "UPDATE jobs SET state = ? WHERE tenant_id = ? AND id = ?"
        );
    }

    #[tokio::test]
    async fn update_only_touches_scoped_tenant() {
        let p = seeded().await;
        TenantScope::new(1_i64)
            .update("jobs")
            .set("state", "closed")
            .filter(col("id").eq(10_i64))
            .execute::<sqlx::Sqlite>(&p)
            .await
            .unwrap();

        let t1: String = sqlx::query_scalar("SELECT state FROM jobs WHERE tenant_id=1")
            .fetch_one(&p)
            .await
            .unwrap();
        let t2: String = sqlx::query_scalar("SELECT state FROM jobs WHERE tenant_id=2")
            .fetch_one(&p)
            .await
            .unwrap();
        assert_eq!(t1, "closed");
        assert_eq!(t2, "open"); // untouched
    }

    #[tokio::test]
    async fn update_with_no_set_is_rejected() {
        let p = seeded().await;
        let err = TenantScope::new(1_i64)
            .update("jobs")
            .execute::<sqlx::Sqlite>(&p)
            .await;
        assert!(matches!(err, Err(crate::TenantScopeError::NoColumns)));
    }

    #[tokio::test]
    async fn setting_tenant_column_is_rejected() {
        let p = seeded().await;
        let err = TenantScope::new(1_i64)
            .update("jobs")
            .set("tenant_id", 2_i64)
            .execute::<sqlx::Sqlite>(&p)
            .await;
        assert!(matches!(
            err,
            Err(crate::TenantScopeError::ReservedTenantColumn(_))
        ));
    }

    #[tokio::test]
    async fn setting_tenant_column_case_variant_is_rejected() {
        let p = seeded().await;
        let err = TenantScope::new(1_i64)
            .update("jobs")
            .set("TENANT_ID", 2_i64)
            .execute::<sqlx::Sqlite>(&p)
            .await;
        assert!(matches!(
            err,
            Err(crate::TenantScopeError::ReservedTenantColumn(_))
        ));
    }
}
