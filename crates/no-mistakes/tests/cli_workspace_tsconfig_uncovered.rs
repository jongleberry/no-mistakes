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
