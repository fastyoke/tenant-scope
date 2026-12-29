# tenant-scope

Tenant-scoped query building for [sqlx](https://github.com/launchbadge/sqlx).

> **You cannot accidentally write a cross-tenant data leak.**

`tenant-scope` is a typed query builder that makes cross-tenant data leaks
structurally impossible in the common case. Every `SELECT` / `INSERT` /
`UPDATE` / `DELETE` built through a `TenantScope` carries a tenant value and
**unconditionally** injects the tenant predicate (`WHERE tenant_id = ?`), or
binds the tenant column value on insert. The only route to an unscoped,
cross-tenant query is a single, loudly-named escape hatch —
`TenantScope::unscoped_cross_tenant()` — so every cross-tenant access is
visible in code review instead of hidden in convention.

## Why

Shared-schema multi-tenancy relies on every query carrying a
`WHERE tenant_id = ?` clause. Forgetting it on a single query silently exposes
one tenant's rows to another — the highest-severity bug class in a
multi-tenant app, and one that ordinary code review misses because a
*missing* clause looks like nothing at all.

Teams usually defend this with runtime assertions plus a bespoke lint that
greps handler source for un-scoped queries. `tenant-scope` moves the
guarantee into the builder: a scoped query has no code path that emits SQL
without the tenant predicate, and the unscoped path is a distinct, greppable
constructor.

## Install

```toml
tenant-scope = { version = "0.1", features = ["sqlite"] }
```

## Quick start

```rust
use tenant_scope::{TenantScope, col, Order};

// One scope per request, built from the caller-resolved tenant identity
// (e.g. a tenant_id claim decoded from a JWT).
let scope = TenantScope::new(tenant_id);

let jobs: Vec<Job> = scope
    .select("jobs")
    .columns(["id", "state", "created_at"])
    .filter(col("state").eq("open"))
    .filter(col("priority").gte(3)) // repeated .filter() -> AND
    .order_by("created_at", Order::Desc)
    .limit(50)
    .fetch_all::<sqlx::Sqlite, Job>(&pool)
    .await?;
// SELECT id, state, created_at FROM jobs
//   WHERE tenant_id = ? AND state = ? AND priority >= ?
//   ORDER BY created_at DESC LIMIT 50
```

## Writes are scoped too

```rust
use tenant_scope::{TenantScope, col};

let scope = TenantScope::new(tenant_id);

// INSERT — the tenant column is bound for you. Setting it yourself is an
// error (`TenantScopeError::ReservedTenantColumn`): the scope owns it.
scope.insert("jobs")
     .set("id", job_id)
     .set("state", "open")
     .execute::<sqlx::Sqlite>(&pool).await?;
// INSERT INTO jobs (tenant_id, id, state) VALUES (?, ?, ?)

// UPDATE — always carries the tenant predicate.
scope.update("jobs")
     .set("state", "closed")
     .filter(col("id").eq(job_id))
     .execute::<sqlx::Sqlite>(&pool).await?;
// UPDATE jobs SET state = ? WHERE tenant_id = ? AND id = ?

// DELETE — same guarantee.
scope.delete("jobs")
     .filter(col("id").eq(job_id))
     .execute::<sqlx::Sqlite>(&pool).await?;
// DELETE FROM jobs WHERE tenant_id = ? AND id = ?
```

Runnable versions of the above live in [`examples/basic_crud.rs`](examples/basic_crud.rs):

```sh
cargo run --no-default-features --features sqlite --example basic_crud
```

## Escape hatch

Real applications have legitimately cross-tenant queries — admin dashboards,
platform tables, aggregate reports. `tenant-scope` does not pretend they
don't exist; it makes them **loud**:

```rust
use tenant_scope::{TenantScope, col};

// The ONLY way to build an unscoped query. `grep -rn unscoped_cross_tenant`
// lists every cross-tenant call site — the living allowlist, enforced in
// code rather than a separate lint.
let all: Vec<Row> = TenantScope::unscoped_cross_tenant()
    .select("jobs")
    .filter(col("state").eq("open"))
    .fetch_all::<sqlx::Sqlite, Row>(&pool)
    .await?;
// SELECT ... FROM jobs WHERE state = ?   (no tenant predicate)
```

Audit every cross-tenant call site in a codebase with:

```sh
grep -rn unscoped_cross_tenant src/
```

The constructor lives behind the default-on `escape-hatch` cargo feature. A
codebase that must never issue a cross-tenant query can build with
`default-features = false`; the constructor then does not exist, and every
cross-tenant call site fails to compile.

Runnable version: [`examples/cross_tenant_report.rs`](examples/cross_tenant_report.rs):

```sh
cargo run --no-default-features --features "sqlite escape-hatch" --example cross_tenant_report
```

## Backends

Enable at least one backend feature:

- `sqlite`
- `postgres`
- `mysql`

Builders are dialect-neutral: the same builder code runs unchanged against
any sqlx `Pool<DB>`, with `push_bind` rendering the correct placeholder per
backend (`?` for SQLite/MySQL, `$1..$n` for Postgres).

The `escape-hatch` feature is **on by default**. Disable it with
`default-features = false` to forbid all cross-tenant queries at compile
time — `TenantScope::unscoped_cross_tenant()` simply won't exist.

## The `SqlValue` funnel

All operands, filter values, insert values, and the tenant value itself pass
through `SqlValue`, a small owned enum (`Null` / `Bool` / `Int` / `Float` /
`Text` / `Bytes`) that implements sqlx's `Encode` + `Type` for every enabled
backend. `From` impls cover `i64`, `i32`, `bool`, `f64`, `String`, `&str`,
`Vec<u8>`, and `Option<T>`, so most call sites never name the type.

Exotic native bind types (Postgres arrays, `interval`, native `uuid` /
`jsonb` columns) are not first-class in this release — pass a UUID as its
string or byte form, and reach for the escape hatch plus raw sqlx for
anything `SqlValue` can't express.

## Not an ORM

No schema, no migrations, no relations, no query planner — just tenant-safe
`SELECT` / `INSERT` / `UPDATE` / `DELETE` builders (with `WHERE`, `ORDER BY`,
`LIMIT`/`OFFSET`, `COUNT`) over sqlx. Joins, subqueries, `GROUP BY`, and
window functions are intentionally out of scope: use the escape hatch or raw
sqlx for those.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/fastyoke/tenant-scope/blob/master/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/fastyoke/tenant-scope/blob/master/LICENSE-MIT))

at your option.

If you pass it on under the Apache License, keep the text of
[NOTICE.md](https://github.com/fastyoke/tenant-scope/blob/master/NOTICE.md) with it, as section 4 of that license asks.
