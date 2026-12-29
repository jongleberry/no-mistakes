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

#[test]
fn vitest_grouped_globs_match_runner_listing() {
    use no_mistakes_rule_kernel::workspace_glob::VitestGlobSet;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-grouped")
        .canonicalize()
        .unwrap();
    let path = root.join("matrix.config.ts");
    let projects = crate::integration_tests::test_support::parse_vitest(
        &std::fs::read_to_string(&path).unwrap(),
        &path,
        &root,
        &root,
        &TsConfig::default(),
    )
    .unwrap();
    let mut files = ignore::WalkBuilder::new(&root)
        .hidden(false)
        .build()
        .map(Result::unwrap)
        .filter(|entry| entry.path().is_file())
        .map(|entry| crate::codebase::ts_source::relative_slash_path(&root, entry.path()))
        .collect::<Vec<_>>();
    files.sort();
    let mut actual = Vec::new();
    for project in projects {
        let set = VitestGlobSet::build(&project.include).unwrap();
        let name = project.policy_name.unwrap();
        for file in files.iter().filter(|file| set.is_match(file)) {
            actual.push(format!("[{name}] {file}"));
        }
    }
    // vitest list --filesOnly --root fixtures/test-plan/vitest-grouped --config matrix.config.ts
    let listing = std::fs::read_to_string(root.join("listing.txt")).unwrap();
    assert_eq!(actual, listing.lines().collect::<Vec<_>>());
}

#[test]
fn vitest_literal_project_directory_applies_to_every_suite() {
    use crate::codebase::test_discovery::{compile_project_filter, ProjectTestFilter};
    use no_mistakes_rule_kernel::workspace_glob::VitestGlobSet;
    use no_mistakes_testing_engine::test_no_unmocked_dynamic_imports::runner_filter;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-boundaries")
        .canonicalize()
        .unwrap();
    let base = root.join("packages/(web)");
    let path = base.join("vitest.config.ts");
    let projects = crate::integration_tests::test_support::parse_vitest(
        &std::fs::read_to_string(&path).unwrap(),
        &path,
        &base,
        &root,
        &TsConfig::default(),
    )
    .unwrap();
    let project = &projects[0];
    let selected = compile_project_filter(project).unwrap();
    assert!(selected.is_match("packages/(web)/src/local.case.ts"));
    assert!(!selected.is_match("packages/web/src/local.case.ts"));
    assert_eq!(project.additional_suites.len(), 2);
    for (patterns, file) in [
        (&project.include, "local.case.ts"),
        (&project.additional_suites[0].include, "sample.test-d.ts"),
        (&project.additional_suites[1].include, "sample.bench.ts"),
    ] {
        let literal = format!("packages/(web)/src/{file}");
        // Reproduce the Windows globset default on every host.
        let windows_default = globset::GlobBuilder::new(&patterns[0])
            .backslash_escape(false)
            .build()
            .unwrap()
            .compile_matcher();
        assert!(!windows_default.is_match(&literal));
        let suite = ProjectTestFilter::from_patterns(patterns, &[]).unwrap();
        assert!(suite.is_match(&literal));
        assert!(build_globset(patterns).unwrap().is_match(&literal));
        let setups = runner_filter::build_globset(patterns).unwrap();
        assert!(setups.is_match(&literal));
        let filter = VitestGlobSet::build(patterns).unwrap();
        assert!(filter.is_match(&literal), "{patterns:?}");
        assert!(!filter.is_match(&format!("packages/web/src/{file}")));
    }
}

#[test]
fn vitest_directory_metacharacters_cannot_change_authored_groups() {
    use no_mistakes_rule_kernel::workspace_glob::{split_workspace_pattern, VitestGlobSet};
    let root = crate::test_support::fixture_root("vitest-pattern-groups");
    for directory in [
        "!app",
        "a[bc]{x,y}",
        "@(a|b)",
        "+(lib)",
        "!(test)",
        "*(a)?(b)",
    ] {
        let patterns = prefix_globs(
            &root,
            &root.join(directory),
            &["./**/*.@(spec|test).ts".into()],
        );
        assert!(!split_workspace_pattern(&patterns[0]).0);
        let filter = VitestGlobSet::build(&patterns).unwrap();
        assert!(
            filter.is_match(&format!("{directory}/a.test.ts")),
            "{patterns:?}"
        );
    }
}

#[test]
fn vitest_literal_special_directory_keeps_the_authored_extglob() {
    use no_mistakes_rule_kernel::workspace_glob::{split_workspace_pattern, VitestGlobSet};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-boundaries")
        .canonicalize()
        .unwrap();
    let base = root.join("!pkg/[lib]/{a,b}/@(web)");
    let path = base.join("vitest.config.ts");
    let projects = crate::integration_tests::test_support::parse_vitest(
        &std::fs::read_to_string(&path).unwrap(),
        &path,
        &base,
        &root,
        &TsConfig::default(),
    )
    .unwrap();
    let patterns = &projects[0].include;
    assert!(!split_workspace_pattern(&patterns[0]).0);
    let filter = VitestGlobSet::build(patterns).unwrap();
    assert!(filter.is_match("!pkg/[lib]/{a,b}/@(web)/src/local.special.ts"));
    assert!(!filter.is_match("!pkg/l/a/web/src/local.special.ts"));
}
