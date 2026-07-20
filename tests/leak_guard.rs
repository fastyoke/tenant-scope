//! The crate's justifying property: no scoped query ever crosses tenants.
#![cfg(feature = "sqlite")]

use sqlx::sqlite::SqlitePoolOptions;
use tenant_scope::{col, TenantScope};

async fn two_tenant_db() -> sqlx::SqlitePool {
    let p = SqlitePoolOptions::new()
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::query("CREATE TABLE jobs (tenant_id INTEGER, id INTEGER, state TEXT)")
        .execute(&p)
        .await
        .unwrap();
    // Tenant A = 1, Tenant B = 2. Same id values to catch missing scoping.
    sqlx::query(
        "INSERT INTO jobs VALUES (1,1,'A-open'),(1,2,'A-shut'),(2,1,'B-open'),(2,2,'B-shut')",
    )
    .execute(&p)
    .await
    .unwrap();
    p
}

#[derive(sqlx::FromRow, Debug)]
struct Job {
    #[allow(dead_code)]
    id: i64,
    state: String,
}

#[tokio::test]
async fn select_never_returns_other_tenant() {
    let p = two_tenant_db().await;
    let rows: Vec<Job> = TenantScope::new(1_i64)
        .select("jobs")
        .columns(["id", "state"])
        .fetch_all::<sqlx::Sqlite, Job>(&p)
        .await
        .unwrap();
    assert!(
        rows.iter().all(|r| r.state.starts_with("A-")),
        "leaked B rows: {rows:?}"
    );
    assert_eq!(rows.len(), 2);
}

#[tokio::test]
async fn count_never_counts_other_tenant() {
    let p = two_tenant_db().await;
    let n = TenantScope::new(1_i64)
        .select("jobs")
        .count::<sqlx::Sqlite>(&p)
        .await
        .unwrap();
    assert_eq!(n, 2);
}

#[tokio::test]
async fn update_never_touches_other_tenant() {
    let p = two_tenant_db().await;
    // Filter matches id=1 in BOTH tenants; scoping must confine it to A.
    TenantScope::new(1_i64)
        .update("jobs")
        .set("state", "A-changed")
        .filter(col("id").eq(1_i64))
        .execute::<sqlx::Sqlite>(&p)
        .await
        .unwrap();
    let b_state: String = sqlx::query_scalar("SELECT state FROM jobs WHERE tenant_id=2 AND id=1")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(b_state, "B-open"); // untouched
}

#[tokio::test]
async fn delete_never_removes_other_tenant() {
    let p = two_tenant_db().await;
    TenantScope::new(1_i64)
        .delete("jobs")
        .filter(col("id").eq(1_i64))
        .execute::<sqlx::Sqlite>(&p)
        .await
        .unwrap();
    let b_rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jobs WHERE tenant_id=2")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(b_rows, 2); // both B rows survive
}

#[tokio::test]
async fn insert_always_stamps_own_tenant() {
    let p = two_tenant_db().await;
    TenantScope::new(1_i64)
        .insert("jobs")
        .set("id", 99_i64)
        .set("state", "A-new")
        .execute::<sqlx::Sqlite>(&p)
        .await
        .unwrap();
    let owner: i64 = sqlx::query_scalar("SELECT tenant_id FROM jobs WHERE id=99")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(owner, 1);
}
