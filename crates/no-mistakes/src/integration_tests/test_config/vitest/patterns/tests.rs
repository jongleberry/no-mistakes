use super::prefix_globs;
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

#[test]
fn vitest_optional_extension_keeps_both_forms_under_project_root() {
    let root = crate::test_support::fixture_root("vitest-pattern-groups");
    let patterns = prefix_globs(&root, &root.join("test"), &["*.spec.ts?(x)".into()]);
    assert_eq!(patterns, ["test/*.spec.ts", "test/*.spec.tsx"]);
}

fn adjacent_project(config: &str) -> crate::integration_tests::types::ConfigProject {
    let root = crate::test_support::fixture_root("vitest-adjacent-groups");
    let path = root.join(config);
    crate::integration_tests::test_support::parse_vitest(
        &std::fs::read_to_string(&path).unwrap(),
        &path,
        &root,
        &root,
        &TsConfig::default(),
    )
    .unwrap()
    .remove(0)
}

fn assert_vitest_listing(include: &[String], exclude: &[String]) {
    let root = crate::test_support::fixture_root("vitest-adjacent-groups");
    let include = build_globset(include).unwrap();
    let exclude = build_globset(exclude).unwrap();
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let mut selected = snapshot
        .paths_for(&root)
        .iter()
        .map(|path| crate::codebase::ts_source::relative_slash_path(&root, path))
        .filter(|path| include.is_match(path) && !exclude.is_match(path))
        .collect::<Vec<_>>();
    selected.sort();
    // vitest list --filesOnly gives the same two paths with either config.
    assert_eq!(
        selected,
        [
            "box/test/oak.integration.fast.test.tsx",
            "box/test/pine.unit.fast.spec.ts"
        ]
    );
}

#[test]
fn vitest_adjacent_groups_includes_and_excludes() {
    let project = adjacent_project("vitest.config.mts");
    assert_vitest_listing(&project.include, &project.exclude);
}

#[test]
fn vitest_adjacent_groups_below_any_folder() {
    let fallback = adjacent_project("computed.config.mts").any_folder;
    assert_vitest_listing(&fallback.include, &fallback.exclude);
    assert!(!build_globset(&fallback.include)
        .unwrap()
        .is_match("box/other/pine.unit.fast.spec.ts"));
}

#[test]
fn vitest_adjacent_groups_require_a_trailing_dot() {
    let pattern = "**/*.(unit|integration).(spec|test)ing.ts".to_owned();
    assert_eq!(
        super::expand(&[pattern]),
        ["**/*.{unit,integration}.(spec|test)ing.ts"]
    );
}
