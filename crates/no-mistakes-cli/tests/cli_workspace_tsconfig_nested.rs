use super::cli_workspace_tsconfig::{
    check, dependencies, dependents, flow_dependencies, modules, nested_discovery_fixture_root,
    paths, vitest_plan_for_change,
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
fn flow_uses_the_covering_config_unless_the_root_config_is_forced() {
    let root = nested_discovery_fixture_root("issue");
    let automatic = flow_dependencies(&root, "it/a.test.mts", None);
    let nodes = automatic["nodes"].as_array().unwrap();
    assert!(
        nodes.iter().any(|node| node["file"] == "web/lib/a.ts"),
        "{automatic}"
    );
    assert!(
        !nodes.iter().any(|node| node["module"] == "@/lib/a"),
        "{automatic}"
    );

    let report = flow_dependencies(&root, "it/a.test.mts", Some("tsconfig.json"));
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

#[test]
fn a_skipped_nested_config_is_reported_when_its_folder_is_followed() {
    for (fixture, kind) in [
        ("invalid-nested", "invalid-config"),
        ("invalid-nested-extends", "invalid-extends"),
    ] {
        let root = nested_discovery_fixture_root(fixture);
        let kinds = |report: &serde_json::Value| -> Vec<(String, String)> {
            report["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| {
                    let text = |key: &str| row[key].as_str().unwrap().to_owned();
                    (text("kind"), text("config"))
                })
                .collect()
        };
        let expected = [(kind.to_owned(), "feature/tsconfig.json".to_owned())];

        let followed = dependencies(&root, "feature/importer.ts", None);
        assert_eq!(kinds(&followed), expected, "{fixture}: {followed:#?}");
        // An importer that lost its aliases is absent from the answer, so the
        // report names the config behind it.
        let missed = dependents(&root, "src/root.ts");
        assert_eq!(kinds(&missed), expected, "{fixture}: {missed:#?}");
        let unrelated = dependencies(&root, "src/root.ts", None);
        assert!(kinds(&unrelated).is_empty(), "{fixture}: {unrelated:#?}");

        let plan = vitest_plan_for_change(&root, "src/root.ts");
        let warnings = plan["warnings"].as_array().unwrap();
        assert!(
            warnings
                .iter()
                .any(|warning| warning["file"] == "feature/tsconfig.json"),
            "{fixture}: {plan:#?}"
        );
    }
    let root = nested_discovery_fixture_root("invalid-nested-extends");
    let transitive = dependencies(&root, "src/entry.ts", None);
    assert_eq!(transitive["diagnostics"][0]["kind"], "invalid-extends");
}

#[test]
fn check_keeps_an_uncovered_solution_file_unowned() {
    // The solution config, its app config and its node config share one folder
    // and none covers the test. `check` must not start resolving `@/a` through
    // one of them, which would report the forbidden dependency.
    let root = nested_discovery_fixture_root("solution-root-legacy");
    let report = check(&root);
    assert_eq!(report["rules"], serde_json::json!([]), "{report:#?}");

    let traversal = dependencies(&root, "src/a.test.ts", None);
    assert_eq!(paths(&traversal), ["src/a.ts"], "{traversal:#?}");
}

#[test]
fn an_unrelated_query_never_names_a_problem_of_a_scanned_config() {
    for (fixture, expected) in [
        ("scan-package-extends", &["invalid-extends"][..]),
        (
            "scan-invalid-reference",
            &["invalid-reference", "invalid-reference"],
        ),
        (
            "scan-broken-reference",
            &["invalid-config", "invalid-config"],
        ),
    ] {
        let root = nested_discovery_fixture_root(fixture);
        let unrelated = dependencies(&root, "src/entry.ts", None);
        assert_eq!(
            unrelated["diagnostics"],
            serde_json::json!([]),
            "{fixture}: {unrelated:#?}"
        );
        let followed = dependencies(&root, "feature/importer.ts", None);
        let kinds = followed["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|diagnostic| diagnostic["kind"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(kinds, expected, "{fixture}: {followed:#?}");
    }
}

#[test]
fn a_plan_warns_when_an_undecided_solution_folder_leaves_a_test_without_a_config() {
    for (fixture, changed, test) in [
        ("solution-undecided-root", "src/a.ts", "src/a.test.ts"),
        (
            "solution-undecided-nested",
            "web/src/a.ts",
            "web/src/a.test.ts",
        ),
    ] {
        let root = nested_discovery_fixture_root(fixture);
        let plan = vitest_plan_for_change(&root, changed);
        assert!(
            plan["warnings"].as_array().unwrap().iter().any(|warning| {
                warning["type"] == "tsconfig-ambiguous-ownership" && warning["file"] == test
            }),
            "{fixture}: {plan:#?}"
        );
    }
}

#[test]
fn an_unrelated_query_never_names_a_test_in_an_undecided_scanned_folder() {
    let root = nested_discovery_fixture_root("solution-undecided-blocked");
    let kinds = |report: &serde_json::Value| {
        report["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|diagnostic| diagnostic["kind"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let unrelated = dependencies(&root, "src/root.ts", None);
    assert_eq!(kinds(&unrelated), ["invalid-config"], "{unrelated:#?}");
    let followed = dependencies(&root, "mid/web/src/a.test.ts", None);
    assert_eq!(
        kinds(&followed),
        ["invalid-config", "ambiguous-ownership"],
        "{followed:#?}"
    );
    // The test could be an importer that lost its aliases. The script of the
    // same folder imports nothing, so it could not.
    let missed = dependents(&root, "src/root.ts");
    assert_eq!(
        kinds(&missed),
        ["invalid-config", "ambiguous-ownership"],
        "{missed:#?}"
    );
    assert_eq!(
        missed["diagnostics"][1]["file"], "mid/web/src/a.test.ts",
        "{missed:#?}"
    );
}

#[test]
fn several_covering_scanned_configs_are_silent_when_one_is_chosen() {
    let root = nested_discovery_fixture_root("scan-overlap");
    let ambiguous = |report: &serde_json::Value| {
        report["diagnostics"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|diagnostic| diagnostic["file"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let chosen = dependencies(&root, "web/src/a.ts", None);
    assert_eq!(paths(&chosen), ["web/src/value.ts"], "{chosen:#?}");
    assert_eq!(ambiguous(&chosen), [] as [&str; 0], "{chosen:#?}");
    // `lib` has two configs with different aliases, and nothing to choose by.
    let undecided = dependencies(&root, "lib/src/b.ts", None);
    assert_eq!(ambiguous(&undecided), ["lib/src/b.ts"], "{undecided:#?}");
    let importers = dependents(&root, "web/src/value.ts");
    assert_eq!(paths(&importers), ["web/src/a.ts"], "{importers:#?}");
    // `lib/src/value.ts` imports nothing and `lib/src/c.ts` only a relative
    // path, so no alias can hide them.
    assert_eq!(ambiguous(&importers), ["lib/src/b.ts"], "{importers:#?}");
    let plan = vitest_plan_for_change(&root, "web/src/value.ts");
    let named = plan["warnings"].as_array().unwrap().iter();
    assert_eq!(
        named.map(|warning| &warning["file"]).collect::<Vec<_>>(),
        ["lib/src/b.ts"],
        "{plan:#?}"
    );
}
