//! Tenant-scoped query building for [sqlx](https://github.com/launchbadge/sqlx).
//!
//! `tenant-scope` is a typed query builder that makes cross-tenant data leaks
//! structurally impossible in the common case. Every `SELECT` / `INSERT` /
//! `UPDATE` / `DELETE` built through a [`TenantScope`] carries a tenant value
//! and **unconditionally** injects the tenant predicate (`WHERE tenant_id = ?`),
//! or binds the tenant column value on insert. The only route to an unscoped,
//! cross-tenant query is a single, loudly-named escape hatch —
//! [`TenantScope::unscoped_cross_tenant`] — so every cross-tenant access is
//! visible in code review instead of hidden in convention.
//!
//! > **You cannot accidentally write a cross-tenant data leak.**
//!
//! # Why
//!
//! Shared-schema multi-tenancy relies on every query carrying a
//! `WHERE tenant_id = ?` clause. Forgetting it on a single query silently
//! exposes one tenant's rows to another — the highest-severity bug class in a
//! multi-tenant app, and one that ordinary code review misses because a
//! *missing* clause looks like nothing at all.
//!
//! Teams usually defend this with runtime assertions plus a bespoke lint that
//! greps handler source for un-scoped queries. `tenant-scope` moves the
//! guarantee into the builder: a scoped query has no code path that emits SQL
//! without the tenant predicate, and the unscoped path is a distinct,
//! greppable constructor.
//!
//! # Quick start
//!
//! ```ignore
//! use tenant_scope::{TenantScope, col};
//!
//! // One scope per request, built from the caller-resolved tenant identity
//! // (e.g. a tenant_id claim decoded from a JWT).
//! let scope = TenantScope::new(tenant_id);
//!
//! let jobs: Vec<Job> = scope
//!     .select("jobs")
//!     .columns(["id", "state", "created_at"])
//!     .filter(col("state").eq("open"))
//!     .filter(col("priority").gte(3)) // repeated .filter() -> AND
//!     .order_by("created_at", tenant_scope::Order::Desc)
//!     .limit(50)
//!     .fetch_all::<sqlx::Sqlite, Job>(&pool)
//!     .await?;
//! // SELECT id, state, created_at FROM jobs
//! //   WHERE tenant_id = ? AND state = ? AND priority >= ?
//! //   ORDER BY created_at DESC LIMIT 50
//! ```
//!
//! # Writes are scoped too
//!
//! ```ignore
//! use tenant_scope::{TenantScope, col};
//!
//! let scope = TenantScope::new(tenant_id);
//!
//! // INSERT — the tenant column is bound for you. Setting it yourself is an
//! // error (`TenantScopeError::ReservedTenantColumn`): the scope owns it.
//! scope.insert("jobs")
//!      .set("id", job_id)
//!      .set("state", "open")
//!      .execute(&pool).await?;
//! // INSERT INTO jobs (tenant_id, id, state) VALUES (?, ?, ?)
//!
//! // UPDATE / DELETE always carry the tenant predicate.
//! scope.update("jobs")
//!      .set("state", "closed")
//!      .filter(col("id").eq(job_id))
//!      .execute(&pool).await?;
//! // UPDATE jobs SET state = ? WHERE tenant_id = ? AND id = ?
//! ```
//!
//! # The escape hatch
//!
//! Real applications have legitimately cross-tenant queries — admin
//! dashboards, platform tables, aggregate reports. `tenant-scope` does not
//! pretend they don't exist; it makes them **loud**:
//!
//! ```ignore
//! use tenant_scope::{TenantScope, col};
//!
//! // The ONLY way to build an unscoped query. `grep -rn unscoped_cross_tenant`
//! // lists every cross-tenant call site — the living allowlist, enforced in
//! // code rather than a separate lint.
//! let all: Vec<Row> = TenantScope::unscoped_cross_tenant()
//!     .select("jobs")
//!     .filter(col("state").eq("open"))
//!     .fetch_all::<sqlx::Sqlite, Row>(&pool)
//!     .await?;
//! // SELECT ... FROM jobs WHERE state = ?   (no tenant predicate)
//! ```
//!
//! The constructor lives behind the default-on `escape-hatch` cargo feature.
//! A codebase that must never issue a cross-tenant query can build with
//! `default-features = false`; the constructor then does not exist, and every
//! cross-tenant call site fails to compile.
//!
//! # The `SqlValue` funnel
//!
//! All operands, filter values, insert values, and the tenant value itself
//! pass through [`SqlValue`], a small owned enum
//! (`Null` / `Bool` / `Int` / `Float` / `Text` / `Bytes`) that implements
//! sqlx's `Encode` + `Type` for every enabled backend. This is what lets a
//! dynamic builder bind heterogeneous values across SQLite, Postgres, and
//! MySQL. `From` impls cover `i64`, `i32`, `bool`, `f64`, `String`, `&str`,
//! `Vec<u8>`, and `Option<T>`, so most call sites never name the type.
//!
//! Exotic native bind types (Postgres arrays, `interval`, native `uuid` /
//! `jsonb` columns) are not first-class in this release — pass a UUID as its
//! string or byte form, and reach for the escape hatch plus raw sqlx for
//! anything `SqlValue` can't express.
//!
//! # Dialects
//!
//! Builders are dialect-neutral. At execution each builder lowers into a
//! `sqlx::QueryBuilder<DB>`, whose `push_bind` renders the correct placeholder
//! per backend (`?` for SQLite and MySQL, `$1..$n` for Postgres) — so the same
//! builder runs unchanged against any sqlx `Pool<DB>`. Table and column
//! identifiers (which cannot be parameterized) are validated against a
//! conservative pattern at build time and rejected otherwise.
//!
//! # Scope
//!
//! This release covers per-request CRUD: `SELECT` (columns, `WHERE` with
//! `AND` / `OR` / comparisons / `IN`, `ORDER BY`, `LIMIT` / `OFFSET`,
//! `COUNT`), single and batch `INSERT`, `UPDATE`, and `DELETE`. Joins,
//! subqueries, `GROUP BY`, and window functions are intentionally out of
//! scope — use the escape hatch or raw sqlx for those.
#![forbid(unsafe_code)]

#[cfg(not(any(feature = "sqlite", feature = "postgres", feature = "mysql")))]
compile_error!(
    "tenant-scope requires at least one backend feature: `sqlite`, `postgres`, or `mysql`."
);

mod error;
mod ident;
mod order;
mod predicate;
mod scope;
mod value;
mod builder;

// TODO(next tasks): uncomment each as its type lands.
// pub use error::TenantScopeError;
// pub use order::Order;
// pub use predicate::{col, or, Column, Predicate};
// pub use scope::TenantScope;
// pub use value::SqlValue;
