//! Compile-fail: `unscoped_cross_tenant` does not exist without the feature.
#[test]
#[cfg(not(feature = "escape-hatch"))]
fn escape_hatch_absent_without_feature() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/escape_hatch_disabled.rs");
}
