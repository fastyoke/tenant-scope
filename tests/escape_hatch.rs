//! The escape hatch emits no tenant predicate, and cross-tenant SELECT sees
//! all tenants.
#![cfg(all(feature = "escape-hatch", feature = "sqlite"))]

use sqlx::sqlite::SqlitePoolOptions;
use tenant_scope::TenantScope;

#[tokio::test]
async fn unscoped_select_sees_all_tenants() {
    let p = SqlitePoolOptions::new()
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::query("CREATE TABLE jobs (tenant_id INTEGER, id INTEGER)")
        .execute(&p)
        .await
        .unwrap();
    sqlx::query("INSERT INTO jobs VALUES (1,1),(2,2),(3,3)")
        .execute(&p)
        .await
        .unwrap();

    let n = TenantScope::unscoped_cross_tenant()
        .select("jobs")
        .count::<sqlx::Sqlite>(&p)
        .await
        .unwrap();
    assert_eq!(n, 3); // all tenants
}

#[tokio::test]
async fn unscoped_insert_writes_no_tenant_column() {
    let p = SqlitePoolOptions::new()
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::query("CREATE TABLE audit (id INTEGER, msg TEXT)")
        .execute(&p)
        .await
        .unwrap();
    // Table has NO tenant_id column — a scoped insert would fail; unscoped works.
    TenantScope::unscoped_cross_tenant()
        .insert("audit")
        .set("id", 1_i64)
        .set("msg", "platform event")
        .execute::<sqlx::Sqlite>(&p)
        .await
        .unwrap();
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM audit")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(n, 1);
}
