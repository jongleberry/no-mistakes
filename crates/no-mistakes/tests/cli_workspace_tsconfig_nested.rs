use super::cli_workspace_tsconfig::{
    dependencies, dependents, flow_dependencies, modules, nested_discovery_fixture_root, paths,
    vitest_plan_for_change,
};

#[test]
fn nested_non_workspace_config_resolves_dependencies_aliases() {
    let root = nested_discovery_fixture_root("issue");
    let report = dependencies(&root, "it/a.test.mts", None);

    assert!(paths(&report).contains(&"web/lib/a.ts"), "{report:#?}");
    assert!(
        report["tsconfig_provenance"]
            .as_array()
            .unwrap()
            .iter()
            .any(|provenance| {
                provenance["importer"] == "it/a.test.mts"
                    && provenance["config"] == "it/tsconfig.json"
            }),
        "{report:#?}"
    );
}

#[test]
fn nested_non_workspace_config_connects_dependents() {
    let root = nested_discovery_fixture_root("issue");
    let report = dependents(&root, "web/lib/a.ts");

    assert!(paths(&report).contains(&"it/a.test.mts"), "{report:#?}");
}

#[test]
fn nested_non_workspace_config_selects_vitest_tests() {
    let root = nested_discovery_fixture_root("issue");
    let plan = vitest_plan_for_change(&root, "web/lib/a.ts");

    assert!(
        plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|test| test["test_file"] == "it/a.test.mts"),
        "{plan:#?}"
    );
}

type NestedDiscoveryCase = (
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
    Option<&'static str>,
);

#[test]
fn nested_discovery_case_matrix() {
    let cases: &[NestedDiscoveryCase] = &[
        (
            "nested-without-paths",
            "feature/importer.ts",
            &[],
            &["@root"],
            Some("feature/tsconfig.json"),
        ),
        (
            "cross-directory-include",
            "feature/importer.ts",
            &["feature/value.ts"],
            &[],
            Some("tsconfig.json"),
        ),
        (
            "coverage-fallback",
            "include/importer.ts",
            &["src/root.ts"],
            &[],
            Some("tsconfig.json"),
        ),
        (
            "coverage-fallback",
            "include/covered.ts",
            &["include/local.ts"],
            &[],
            Some("include/tsconfig.json"),
        ),
        (
            "coverage-fallback",
            "exclude/importer.ts",
            &["src/root.ts"],
            &[],
            Some("tsconfig.json"),
        ),
        (
            "coverage-fallback",
            "exclude/covered.ts",
            &["exclude/local.ts"],
            &[],
            Some("exclude/tsconfig.json"),
        ),
        (
            "coverage-fallback",
            "files/importer.ts",
            &["src/root.ts"],
            &[],
            Some("tsconfig.json"),
        ),
        (
            "coverage-fallback",
            "files/covered.ts",
            &["files/local.ts"],
            &[],
            Some("files/tsconfig.json"),
        ),
        (
            "extends-root",
            "feature/importer.ts",
            &["src/root.ts"],
            &[],
            Some("feature/tsconfig.json"),
        ),
        (
            "extends-package",
            "feature/importer.ts",
            &["packages/base/value.ts"],
            &[],
            Some("feature/tsconfig.json"),
        ),
        (
            "two-levels",
            "mid/leaf/importer.ts",
            &["mid/leaf/value.ts"],
            &[],
            Some("mid/leaf/tsconfig.json"),
        ),
        (
            "jsconfig",
            "feature/importer.ts",
            &["src/value.ts"],
            &[],
            Some("feature/jsconfig.json"),
        ),
        (
            "jsconfig",
            "feature/importer.js",
            &["src/value.ts"],
            &[],
            Some("feature/jsconfig.json"),
        ),
        (
            "js-allow",
            "feature/importer.js",
            &["src/root.ts"],
            &[],
            Some("tsconfig.json"),
        ),
        (
            "js-default",
            "feature/importer.js",
            &["src/root.ts"],
            &[],
            Some("tsconfig.json"),
        ),
        (
            "jsconfig",
            "both/importer.ts",
            &["both/ts.ts"],
            &[],
            Some("both/tsconfig.json"),
        ),
        (
            "invalid-nested",
            "feature/importer.ts",
            &["src/root.ts"],
            &[],
            Some("tsconfig.json"),
        ),
        (
            "no-covering-config",
            "feature/importer.ts",
            &[],
            &["@root"],
            Some("feature/tsconfig.json"),
        ),
        (
            "covering-beats-nearest-uncovered",
            "feature/importer.ts",
            &["src/root.ts"],
            &[],
            Some("tsconfig.json"),
        ),
        (
            "invalid-workspace",
            "packages/broken/importer.ts",
            &[],
            &["@root"],
            None,
        ),
        (
            "ambiguous-references",
            "shared/importer.ts",
            &[],
            &["@shared"],
            Some("tsconfig.json"),
        ),
        (
            "solution-references",
            "zz/app/importer.ts",
            &["zz/app/value.ts"],
            &[],
            Some("zz/app/tsconfig.json"),
        ),
        (
            "workspace-package",
            "packages/app/importer.ts",
            &["packages/app/value.ts"],
            &[],
            Some("packages/app/tsconfig.json"),
        ),
        (
            "shadowed-alias",
            "feature/importer.ts",
            &["feature/local.ts"],
            &[],
            Some("feature/tsconfig.json"),
        ),
        (
            "sibling-alias",
            "a/importer.ts",
            &["a/value.ts"],
            &[],
            Some("a/tsconfig.json"),
        ),
        (
            "sibling-alias",
            "b/importer.ts",
            &["b/value.ts"],
            &[],
            Some("b/tsconfig.json"),
        ),
    ];

    for (fixture, importer, expected_paths, expected_modules, expected_config) in cases {
        let report = dependencies(&nested_discovery_fixture_root(fixture), importer, None);
        assert_eq!(
            &paths(&report),
            expected_paths,
            "{fixture}/{importer}: {report:#?}"
        );
        assert_eq!(
            &modules(&report),
            expected_modules,
            "{fixture}/{importer}: {report:#?}"
        );
        let provenance = report["tsconfig_provenance"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["importer"] == *importer)
            .unwrap_or_else(|| panic!("missing provenance for {fixture}/{importer}: {report:#?}"));
        match expected_config {
            Some(config) => assert_eq!(
                provenance["config"], *config,
                "{fixture}/{importer}: {report:#?}"
            ),
            None => assert!(
                provenance["config"].is_null(),
                "{fixture}/{importer}: {report:#?}"
            ),
        }
    }
}

#[test]
fn flow_keeps_legacy_rooted_resolution_outside_dependency_traversal() {
    let root = nested_discovery_fixture_root("issue");
    let report = flow_dependencies(&root, "it/a.test.mts");
    let nodes = report["nodes"].as_array().unwrap();

    assert!(
        nodes.iter().any(|node| node["module"] == "@/lib/a"),
        "{report:#?}"
    );
    assert!(
        !nodes.iter().any(|node| node["file"] == "web/lib/a.ts"),
        "{report:#?}"
    );
}

#[test]
fn explicit_tsconfig_still_forces_one_resolver_for_nested_discovery() {
    let root = nested_discovery_fixture_root("issue");
    let report = dependencies(&root, "it/a.test.mts", Some("tsconfig.json"));

    assert!(!paths(&report).contains(&"web/lib/a.ts"), "{report:#?}");
    assert!(modules(&report).contains(&"@/lib/a"), "{report:#?}");
    assert!(
        report["tsconfig_provenance"]
            .as_array()
            .unwrap()
            .iter()
            .any(|provenance| {
                provenance["importer"] == "it/a.test.mts"
                    && provenance["config"] == "tsconfig.json"
                    && provenance["forced"] == true
            }),
        "{report:#?}"
    );
}
