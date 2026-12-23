use super::cli_workspace_tsconfig::{
    dependencies, dependents, nested_discovery_fixture_root, paths, vitest_plan_for_change,
};

type UncoveredFallbackCase = (&'static str, &'static str, &'static str, &'static str);

#[test]
fn uncovered_files_fall_back_to_the_nearest_valid_config() {
    let cases: &[UncoveredFallbackCase] = &[
        (
            "uncovered-exclude-tests",
            "src/a.test.ts",
            "src/a.ts",
            "tsconfig.json",
        ),
        (
            "uncovered-include-src",
            "tests/a.test.ts",
            "src/a.ts",
            "tsconfig.json",
        ),
        (
            "uncovered-js-no-allow",
            "tests/a.test.js",
            "src/a.ts",
            "tsconfig.json",
        ),
        (
            "uncovered-nested-excludes-tests",
            "nested/src/a.test.ts",
            "nested/src/a.ts",
            "nested/tsconfig.json",
        ),
    ];

    for (fixture, importer, target, config) in cases {
        let root = nested_discovery_fixture_root(fixture);
        let dependencies = dependencies(&root, importer, None);
        assert!(
            paths(&dependencies).contains(target),
            "{fixture} dependencies: {dependencies:#?}"
        );
        assert!(
            dependencies["tsconfig_provenance"]
                .as_array()
                .unwrap()
                .iter()
                .any(|provenance| {
                    provenance["importer"] == *importer && provenance["config"] == *config
                }),
            "{fixture} provenance: {dependencies:#?}"
        );

        let dependents = dependents(&root, target);
        assert!(
            paths(&dependents).contains(importer),
            "{fixture} dependents: {dependents:#?}"
        );

        let plan = vitest_plan_for_change(&root, target);
        assert!(
            plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|test| test["test_file"] == *importer),
            "{fixture} tests plan: {plan:#?}"
        );
    }
}

#[test]
fn uncovered_files_in_solution_projects_pick_a_deterministic_fallback() {
    // Each nested `web/` holds a solution-style `tsconfig.json` with `files`
    // empty plus referenced `tsconfig.app.json`/`tsconfig.node.json` siblings.
    // No config covers the excluded test, so ownership falls back: the primary
    // when it declares aliases, the shared sibling projection when every
    // sibling agrees, or the nearest ancestor config otherwise.
    let cases: &[UncoveredFallbackCase] = &[
        (
            "solution-aliases-in-primary",
            "web/src/a.test.ts",
            "web/src/a.ts",
            "web/tsconfig.json",
        ),
        (
            "solution-aliases-shared-siblings",
            "web/src/a.test.ts",
            "web/src/a.ts",
            "web/tsconfig.app.json",
        ),
        (
            "solution-aliases-different-siblings",
            "web/src/a.test.ts",
            "src/root.ts",
            "tsconfig.json",
        ),
        (
            "solution-no-aliases-in-directory",
            "web/src/a.test.ts",
            "src/root.ts",
            "tsconfig.json",
        ),
        (
            "solution-base-url-in-primary",
            "web/src/a.test.ts",
            "web/src/a.ts",
            "web/tsconfig.json",
        ),
        (
            "solution-base-url-shared-siblings",
            "web/src/a.test.ts",
            "web/src/a.ts",
            "web/tsconfig.app.json",
        ),
    ];

    for (fixture, importer, target, config) in cases {
        let root = nested_discovery_fixture_root(fixture);
        let dependencies = dependencies(&root, importer, None);
        assert!(
            paths(&dependencies).contains(target),
            "{fixture} dependencies: {dependencies:#?}"
        );
        assert!(
            dependencies["tsconfig_provenance"]
                .as_array()
                .unwrap()
                .iter()
                .any(|provenance| {
                    provenance["importer"] == *importer && provenance["config"] == *config
                }),
            "{fixture} provenance: {dependencies:#?}"
        );

        let dependents = dependents(&root, target);
        assert!(
            paths(&dependents).contains(importer),
            "{fixture} dependents: {dependents:#?}"
        );

        let plan = vitest_plan_for_change(&root, target);
        assert!(
            plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|test| test["test_file"] == *importer)
                .flat_map(|test| test["reasons"].as_array().unwrap().iter())
                .any(|reason| {
                    reason["via"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|via| via == "dependency")
                }),
            "{fixture} tests plan must link the test through the alias dependency, not only name correspondence: {plan:#?}"
        );
    }
}

#[test]
fn solution_project_tests_without_alias_imports_stay_unlinked() {
    let cases: &[(&'static str, &'static str, &'static str)] = &[
        (
            "solution-aliases-in-primary-clean",
            "web/src/a.test.ts",
            "web/src/a.ts",
        ),
        (
            "solution-aliases-shared-siblings-clean",
            "web/src/a.test.ts",
            "web/src/a.ts",
        ),
        (
            "solution-aliases-different-siblings-clean",
            "web/src/a.test.ts",
            "src/root.ts",
        ),
        (
            "solution-no-aliases-in-directory-clean",
            "web/src/a.test.ts",
            "src/root.ts",
        ),
    ];

    for (fixture, importer, target) in cases {
        let root = nested_discovery_fixture_root(fixture);
        let dependents = dependents(&root, target);
        assert!(
            !paths(&dependents).contains(importer),
            "{fixture} dependents must not invent a link: {dependents:#?}"
        );

        // Vitest also selects tests by source/test name correspondence, which
        // is correct behavior unrelated to aliases. What must not appear is a
        // dependency reason: without an alias import there is no import link.
        let plan = vitest_plan_for_change(&root, target);
        let dependency_linked = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|test| test["test_file"] == *importer)
            .flat_map(|test| test["reasons"].as_array().unwrap().iter())
            .any(|reason| {
                reason["via"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|via| via == "dependency")
            });
        assert!(
            !dependency_linked,
            "{fixture} tests plan must not link an import-less test through dependencies: {plan:#?}"
        );
    }
}
