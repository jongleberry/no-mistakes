// no-mistakes-disable-file test-correspondence: CLI graph and runner coverage for workspace GraphQL imports
use super::*;

#[test]
fn graphql_package_imports_follow_require_exports_and_plain_subpaths() {
    let fixture = crate::saved_fixture::materialize("test-plan", "graphql-package-imports");
    let root = fixture.path();
    let fields = "packages/gql/src/fields.graphql";
    let name = "packages/plain/name.graphql";
    let forward = report(root, &["dependencies", "src/query.graphql"]);
    assert_eq!(paths(&forward), [fields, name], "{forward}");
    assert_eq!(forward["diagnostics"], json!([]), "{forward}");
    for changed in [fields, name] {
        let reverse = report(root, &["dependents", changed]);
        assert_eq!(
            paths(&reverse),
            ["src/query.graphql", "src/viewer.test.ts"],
            "{reverse}"
        );
        assert!(
            has_edge(&reverse, "src/query.graphql", 1, "asset"),
            "{reverse}"
        );
        let importers = report(root, &["importers", changed]);
        assert_eq!(
            importers["directImporters"],
            json!(["src/query.graphql"]),
            "{importers}"
        );
        assert_ne!(importers["partial"], true, "{importers}");
    }
}

#[test]
fn graphql_package_imports_select_vitest_for_changed_and_deleted_fragments() {
    let fixture = crate::saved_fixture::materialize("test-plan", "graphql-package-imports");
    let root = fixture.path();
    let changed = "packages/gql/src/fields.graphql";
    crate::git_tracked_rule::git(root, &["init", "-q"]);
    crate::git_tracked_rule::git(root, &["add", "."]);
    let check_plan = || {
        let plan = report(
            root,
            &[
                "tests",
                "plan",
                "vitest",
                "--full-suite-threshold",
                "off",
                "--changed-file",
                changed,
            ],
        );
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        assert_eq!(
            plan["selected_tests"].as_array().unwrap().len(),
            1,
            "{plan}"
        );
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "src/viewer.test.ts",
            "{plan}"
        );
    };
    check_plan();
    std::fs::remove_file(root.join(changed)).unwrap();
    check_plan();
}
