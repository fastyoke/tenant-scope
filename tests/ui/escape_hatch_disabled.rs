// With `escape-hatch` disabled, the constructor must not exist.
fn main() {
    let _ = tenant_scope::TenantScope::unscoped_cross_tenant();
}
