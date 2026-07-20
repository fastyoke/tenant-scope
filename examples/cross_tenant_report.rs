//! Cross-tenant reporting via the loud escape hatch.
//!
//! Audit every cross-tenant query in a codebase with:
//!     grep -rn unscoped_cross_tenant src/
//!
//! Run: cargo run --no-default-features --features "sqlite escape-hatch" --example cross_tenant_report

#[cfg(feature = "escape-hatch")]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use sqlx::sqlite::SqlitePoolOptions;
    use tenant_scope::TenantScope;

    let pool = SqlitePoolOptions::new().connect("sqlite::memory:").await?;
    sqlx::query("CREATE TABLE jobs (tenant_id INTEGER, id INTEGER)")
        .execute(&pool)
        .await?;
    sqlx::query("INSERT INTO jobs VALUES (1,1),(2,2),(3,3)")
        .execute(&pool)
        .await?;

    // Platform-wide count across ALL tenants — deliberately unscoped.
    let total = TenantScope::unscoped_cross_tenant()
        .select("jobs")
        .count::<sqlx::Sqlite>(&pool)
        .await?;
    println!("total jobs across all tenants: {total}");
    assert_eq!(total, 3);
    Ok(())
}

#[cfg(not(feature = "escape-hatch"))]
fn main() {
    eprintln!("this example requires the `escape-hatch` feature");
}
