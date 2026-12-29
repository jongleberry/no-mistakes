use crate::codebase::ts_resolver::TsConfig;
use crate::integration_tests::project_config::build_globset;

#[test]
fn vitest_grouped_test_names_and_optional_extensions() {
    let root = crate::test_support::fixture_root("vitest-pattern-groups");
    let path = root.join("vitest.config.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    let projects = crate::integration_tests::test_support::parse_vitest(
        &source,
        &path,
        &root,
        &root,
        &TsConfig::default(),
    )
    .unwrap();
    let filter = build_globset(&projects[0].include).unwrap();
    assert!(filter.is_match("test/cart.test.ts"));
    assert!(filter.is_match("test/items.spec.tsx"));
    assert!(!filter.is_match("test/items.spec.tsxx"));
    assert!(!filter.is_match("test/items.helper.ts"));
}
