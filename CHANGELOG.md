# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-07-20

### Added
- Initial release. Tenant-scoped `SELECT` / `INSERT` / `UPDATE` / `DELETE`
  builders for sqlx that unconditionally inject `WHERE tenant_id = ?` (or
  bind the tenant column on insert).
- `TenantScope::new` / `with_column`; predicate constructors (`col`, `eq`/`ne`/
  `lt`/`lte`/`gt`/`gte`/`r#in`/`is_null`/`is_not_null`, `or`); `ORDER BY`,
  `LIMIT`/`OFFSET`, `COUNT`.
- `SqlValue` bind funnel with `From` impls for the common Rust scalar types.
- Loud, greppable escape hatch `TenantScope::unscoped_cross_tenant()` behind the
  default-on `escape-hatch` feature.
- Backend features `sqlite`, `postgres`, `mysql`; leak-guard test suite.

[0.1.0]: https://github.com/fastyoke/tenant-scope/releases/tag/v0.1.0
