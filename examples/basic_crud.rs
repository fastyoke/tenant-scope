//! Run: cargo run --no-default-features --features sqlite --example basic_crud
use sqlx::sqlite::SqlitePoolOptions;
use tenant_scope::{col, Order, TenantScope};

#[derive(sqlx::FromRow, Debug)]
#[allow(dead_code)] // fields are read via the derived `Debug` impl, not directly
struct Job {
    id: i64,
    state: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pool = SqlitePoolOptions::new().connect("sqlite::memory:").await?;
    sqlx::query("CREATE TABLE jobs (tenant_id INTEGER, id INTEGER, state TEXT)")
        .execute(&pool)
        .await?;

    let scope = TenantScope::new(42_i64);

    scope
        .insert("jobs")
        .set("id", 1_i64)
        .set("state", "open")
        .execute::<sqlx::Sqlite>(&pool)
        .await?;
    scope
        .insert("jobs")
        .set("id", 2_i64)
        .set("state", "open")
        .execute::<sqlx::Sqlite>(&pool)
        .await?;

    scope
        .update("jobs")
        .set("state", "closed")
        .filter(col("id").eq(1_i64))
        .execute::<sqlx::Sqlite>(&pool)
        .await?;

    let jobs: Vec<Job> = scope
        .select("jobs")
        .columns(["id", "state"])
        .order_by("id", Order::Asc)
        .fetch_all::<sqlx::Sqlite, Job>(&pool)
        .await?;
    println!("{jobs:?}");
    assert_eq!(jobs.len(), 2);
    Ok(())
}
