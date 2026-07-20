#![cfg(feature = "sqlite")]
//! Behavioral checks for ORDER BY / LIMIT / IN / OR through the public API.

use sqlx::sqlite::SqlitePoolOptions;
use tenant_scope::{col, Order, TenantScope};

#[tokio::test]
async fn select_orders_and_limits() {
    let pool = SqlitePoolOptions::new()
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::query("CREATE TABLE t (tenant_id INTEGER, id INTEGER)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO t VALUES (1,3),(1,1),(1,2),(2,9)")
        .execute(&pool)
        .await
        .unwrap();

    #[derive(sqlx::FromRow)]
    struct Rec {
        id: i64,
    }

    let rows: Vec<Rec> = TenantScope::new(1_i64)
        .select("t")
        .columns(["id"])
        .order_by("id", Order::Asc)
        .limit(2)
        .fetch_all::<sqlx::Sqlite, Rec>(&pool)
        .await
        .unwrap();
    let ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
    assert_eq!(ids, vec![1, 2]);
}

#[tokio::test]
async fn in_list_and_or() {
    let pool = SqlitePoolOptions::new()
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::query("CREATE TABLE t (tenant_id INTEGER, id INTEGER, kind TEXT)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO t VALUES (1,1,'a'),(1,2,'b'),(1,3,'c'),(2,4,'a')")
        .execute(&pool)
        .await
        .unwrap();

    let n = TenantScope::new(1_i64)
        .select("t")
        .filter(col("id").r#in([1_i64, 2]))
        .count::<sqlx::Sqlite>(&pool)
        .await
        .unwrap();
    assert_eq!(n, 2);

    let n2 = TenantScope::new(1_i64)
        .select("t")
        .filter(tenant_scope::or([col("kind").eq("a"), col("kind").eq("c")]))
        .count::<sqlx::Sqlite>(&pool)
        .await
        .unwrap();
    assert_eq!(n2, 2);
}
