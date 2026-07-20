//! The SqlValue bind funnel.

/// An owned SQL bind value. Every operand, filter value, insert value, and
/// the tenant value itself funnels through this enum so a dynamic builder can
/// bind heterogeneous values across SQLite, Postgres, and MySQL.
///
/// Exotic native bind types (Postgres arrays, `interval`, native `uuid` /
/// `jsonb` columns) are intentionally out of scope; pass a UUID as its string
/// or byte form and use the escape hatch + raw sqlx for anything else.
#[derive(Debug, Clone, PartialEq)]
pub enum SqlValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Bytes(Vec<u8>),
}

impl From<i64> for SqlValue {
    fn from(v: i64) -> Self {
        SqlValue::Int(v)
    }
}
impl From<i32> for SqlValue {
    fn from(v: i32) -> Self {
        SqlValue::Int(v as i64)
    }
}
impl From<bool> for SqlValue {
    fn from(v: bool) -> Self {
        SqlValue::Bool(v)
    }
}
impl From<f64> for SqlValue {
    fn from(v: f64) -> Self {
        SqlValue::Float(v)
    }
}
impl From<String> for SqlValue {
    fn from(v: String) -> Self {
        SqlValue::Text(v)
    }
}
impl From<&str> for SqlValue {
    fn from(v: &str) -> Self {
        SqlValue::Text(v.to_string())
    }
}
impl From<Vec<u8>> for SqlValue {
    fn from(v: Vec<u8>) -> Self {
        SqlValue::Bytes(v)
    }
}
impl From<&[u8]> for SqlValue {
    fn from(v: &[u8]) -> Self {
        SqlValue::Bytes(v.to_vec())
    }
}
impl<T> From<Option<T>> for SqlValue
where
    T: Into<SqlValue>,
{
    fn from(v: Option<T>) -> Self {
        match v {
            Some(inner) => inner.into(),
            None => SqlValue::Null,
        }
    }
}

/// Bind a `SqlValue` into an in-flight `QueryBuilder` by matching the variant
/// and pushing the concrete inner type. This sidesteps sqlx's requirement
/// that a bound value have a single static `type_info` — each `push_bind`
/// call is monomorphized on the concrete type, and `push_bind` renders the
/// correct per-dialect placeholder.
// called by builder lowering in later tasks
#[allow(dead_code)]
pub(crate) fn push_value<'q, DB>(qb: &mut sqlx::QueryBuilder<'q, DB>, value: SqlValue)
where
    DB: sqlx::Database,
    for<'a> i64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> f64: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> bool: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> String: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> Vec<u8>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
    for<'a> Option<i64>: sqlx::Encode<'a, DB> + sqlx::Type<DB>,
{
    match value {
        SqlValue::Null => {
            qb.push_bind(None::<i64>);
        }
        SqlValue::Bool(b) => {
            qb.push_bind(b);
        }
        SqlValue::Int(i) => {
            qb.push_bind(i);
        }
        SqlValue::Float(f) => {
            qb.push_bind(f);
        }
        SqlValue::Text(s) => {
            qb.push_bind(s);
        }
        SqlValue::Bytes(b) => {
            qb.push_bind(b);
        }
    }
}

/// Bind a `SqlValue` onto a `QueryAs`, for actual execution.
///
/// `push_value` above writes into a *throwaway* `QueryBuilder<DB>` solely to
/// render dialect-correct placeholder text (`?` vs `$1`) into an owned SQL
/// string; that `QueryBuilder` is discarded via `.into_sql()` and never
/// executed. Real binding happens here, against a `QueryAs` built from that
/// owned SQL string via `sqlx::query_as::<DB, T>(&sql)`.
///
/// This split exists because `QueryBuilder<'args, DB>::build_query_as` ties
/// its returned `QueryAs`'s borrow to the *exact* `'args` lifetime on the
/// builder (via the associated `DB::Arguments<'args>` type, which is
/// effectively invariant for a *generic* `DB`). That makes it impossible to
/// hold a `QueryBuilder` across an `.await` in a function generic over `DB`
/// — the borrow checker rejects it even though the equivalent code
/// monomorphized for a concrete `DB` (e.g. `sqlx::Sqlite`) compiles fine.
/// Building the SQL text, then binding independently via owned `SqlValue`s
/// against a fresh `sqlx::query_as::<DB, T>(&sql)`, sidesteps the borrow
/// entirely: `Query`/`QueryAs`'s own `'q` is tied to the owned `&sql`
/// reference, not to a builder that must outlive the `.await`.
pub(crate) fn bind_query_as<'q, DB, O>(
    query: sqlx::query::QueryAs<'q, DB, O, <DB as sqlx::Database>::Arguments<'q>>,
    value: SqlValue,
) -> sqlx::query::QueryAs<'q, DB, O, <DB as sqlx::Database>::Arguments<'q>>
where
    DB: sqlx::Database,
    i64: sqlx::Encode<'q, DB> + sqlx::Type<DB>,
    f64: sqlx::Encode<'q, DB> + sqlx::Type<DB>,
    bool: sqlx::Encode<'q, DB> + sqlx::Type<DB>,
    String: sqlx::Encode<'q, DB> + sqlx::Type<DB>,
    Vec<u8>: sqlx::Encode<'q, DB> + sqlx::Type<DB>,
    Option<i64>: sqlx::Encode<'q, DB> + sqlx::Type<DB>,
{
    match value {
        SqlValue::Null => query.bind(None::<i64>),
        SqlValue::Bool(b) => query.bind(b),
        SqlValue::Int(i) => query.bind(i),
        SqlValue::Float(f) => query.bind(f),
        SqlValue::Text(s) => query.bind(s),
        SqlValue::Bytes(b) => query.bind(b),
    }
}

/// Bind a `SqlValue` onto a `Query` (no row type), for INSERT/UPDATE/DELETE
/// execution. Sibling of [`bind_query_as`]; same rationale.
pub(crate) fn bind_query<'q, DB>(
    query: sqlx::query::Query<'q, DB, <DB as sqlx::Database>::Arguments<'q>>,
    value: SqlValue,
) -> sqlx::query::Query<'q, DB, <DB as sqlx::Database>::Arguments<'q>>
where
    DB: sqlx::Database,
    i64: sqlx::Encode<'q, DB> + sqlx::Type<DB>,
    f64: sqlx::Encode<'q, DB> + sqlx::Type<DB>,
    bool: sqlx::Encode<'q, DB> + sqlx::Type<DB>,
    String: sqlx::Encode<'q, DB> + sqlx::Type<DB>,
    Vec<u8>: sqlx::Encode<'q, DB> + sqlx::Type<DB>,
    Option<i64>: sqlx::Encode<'q, DB> + sqlx::Type<DB>,
{
    match value {
        SqlValue::Null => query.bind(None::<i64>),
        SqlValue::Bool(b) => query.bind(b),
        SqlValue::Int(i) => query.bind(i),
        SqlValue::Float(f) => query.bind(f),
        SqlValue::Text(s) => query.bind(s),
        SqlValue::Bytes(b) => query.bind(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_impls_map_to_variants() {
        assert!(matches!(SqlValue::from(5_i64), SqlValue::Int(5)));
        assert!(matches!(SqlValue::from(5_i32), SqlValue::Int(5)));
        assert!(matches!(SqlValue::from(true), SqlValue::Bool(true)));
        assert!(matches!(SqlValue::from(1.5_f64), SqlValue::Float(_)));
        assert!(matches!(SqlValue::from("hi"), SqlValue::Text(_)));
        assert!(matches!(
            SqlValue::from(String::from("hi")),
            SqlValue::Text(_)
        ));
        assert!(matches!(SqlValue::from(vec![1_u8, 2]), SqlValue::Bytes(_)));
        assert!(matches!(SqlValue::from(None::<i64>), SqlValue::Null));
        assert!(matches!(SqlValue::from(Some(3_i64)), SqlValue::Int(3)));
    }

    // Proves the lowering helper binds each variant against a real backend
    // by building a query with placeholders and running it.
    #[tokio::test]
    async fn push_value_binds_against_sqlite() {
        use sqlx::sqlite::SqlitePoolOptions;
        use sqlx::Row;

        let pool = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();

        for v in [
            SqlValue::Int(7),
            SqlValue::Float(2.5),
            SqlValue::Bool(true),
            SqlValue::Text("x".into()),
            SqlValue::Bytes(vec![9, 9]),
            SqlValue::Null,
        ] {
            let mut qb: sqlx::QueryBuilder<sqlx::Sqlite> = sqlx::QueryBuilder::new("SELECT ");
            push_value(&mut qb, v);
            qb.push(" AS c");
            let row = qb.build().fetch_one(&pool).await.unwrap();
            assert_eq!(row.len(), 1);
        }
    }
}
