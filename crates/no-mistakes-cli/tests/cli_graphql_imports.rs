// no-mistakes-disable-file test-correspondence: exercises GraphQL document edges across graph and runner commands through the compiled CLI
use crate::common::{run, stdout};
use serde_json::{json, Value};
use std::path::Path;

fn report(root: &Path, args: &[&str]) -> Value {
    let mut command = args.to_vec();
    command.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&command);
    assert!(output.status.success(), "{args:?}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn paths(report: &Value) -> Vec<&str> {
    let mut paths: Vec<_> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    paths.sort_unstable();
    paths
}

#[test]
fn graphql_imports_connect_documents_to_both_runners() {
    let fixture = crate::saved_fixture::materialize("test-plan", "graphql-imports");
    let root = fixture.path();
    let changed = "src/DateTime.graphql";
    let forward = report(root, &["dependencies", "src/article.ts"]);
    assert_eq!(
        paths(&forward),
        [
            "src/Article.graphql",
            "src/Credentials.graphql",
            "src/DateTime.graphql",
            "src/Versions.graphql"
        ],
        "{forward}"
    );
    let reverse = report(root, &["dependents", changed]);
    assert_eq!(
        paths(&reverse),
        [
            "src/Article.graphql",
            "src/Credentials.graphql",
            "src/article.test.ts",
            "src/article.ts"
        ],
        "{reverse}"
    );
    let importers = report(root, &["importers", changed]);
    assert_eq!(
        importers["directImporters"],
        json!(["src/Credentials.graphql"]),
        "{importers}"
    );
    let impact = report(root, &["impacted-checks", changed]);
    for runner in ["vitest", "jest"] {
        let plan = report(
            root,
            &[
                "tests",
                "plan",
                runner,
                "--full-suite-threshold",
                "off",
                "--changed-file",
                changed,
            ],
        );
        assert_eq!(plan["warnings"], json!([]), "{plan}");
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "src/article.test.ts",
            "{plan}"
        );
        assert!(
            impact["checks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|check| check["name"] == runner
                    && check["files"] == json!(["src/article.test.ts"])),
            "{impact}"
        );
    }
}

#[test]
fn graphql_imports_keep_valid_edges_and_report_gaps() {
    let fixture = crate::saved_fixture::materialize("test-plan", "graphql-import-gaps");
    let root = fixture.path();
    let forward = report(root, &["dependencies", "src/card.ts"]);
    assert_eq!(
        paths(&forward),
        ["src/fragment.graphql", "src/query.graphql"],
        "{forward}"
    );
    let diagnostics = forward["diagnostics"].as_array().unwrap();
    for detail in [
        "Unresolved GraphQL import: @fixture/gql/private.graphql",
        "Unresolved GraphQL import: ./missing.graphql",
        "Computed GraphQL import",
        "dynamicDocument",
        "Invalid GraphQL import",
        "unterminated",
    ] {
        assert!(
            diagnostics
                .iter()
                .any(|gap| gap["file"] == "src/query.graphql"
                    && gap["detail"]
                        .as_str()
                        .is_some_and(|text| text.contains(detail))),
            "{forward}"
        );
    }
    let reverse = report(root, &["dependents", "src/fragment.graphql"]);
    assert_eq!(
        paths(&reverse),
        ["src/card.test.ts", "src/card.ts", "src/query.graphql"],
        "{reverse}"
    );
    let importers = report(root, &["importers", "src/fragment.graphql"]);
    assert_eq!(
        importers["directImporters"],
        json!(["src/query.graphql"]),
        "{importers}"
    );
    let with_tests = report(root, &["importers", "src/fragment.graphql", "--tests"]);
    assert_eq!(with_tests["directImporters"], importers["directImporters"]);
    assert_eq!(with_tests["incompleteFiles"], importers["incompleteFiles"]);
    assert_eq!(with_tests["partial"], true, "{with_tests}");
    assert_eq!(importers["partial"], true, "{importers}");
    for (file, detail) in [
        ("src/fragment.graphql", "onlyGap"),
        (
            "src/query.graphql",
            "Unresolved GraphQL import: ./missing.graphql",
        ),
        ("src/query.graphql", "Computed GraphQL import"),
        ("src/query.graphql", "Invalid GraphQL import"),
    ] {
        assert!(
            importers["incompleteFiles"]
                .as_array()
                .unwrap()
                .iter()
                .any(|gap| {
                    gap["file"] == file && gap["message"].as_str().unwrap().contains(detail)
                }),
            "{importers}"
        );
    }
    assert_ne!(reverse["diagnostics"], json!([]), "{reverse}");
    let plan = report(
        root,
        &[
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            "src/fragment.graphql",
        ],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "src/card.test.ts",
        "{plan}"
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert!(
        plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["file"] == "src/query.graphql"
                && warning["message"]
                    .as_str()
                    .is_some_and(|text| text.contains("Unresolved GraphQL import"))
        }),
        "{plan}"
    );
    let script = report(root, &["dependents", "src/card.ts"]);
    assert_eq!(script["diagnostics"], json!([]), "{script}");
}

fn has_edge(report: &Value, path: &str, depth: u64, via: &str) -> bool {
    report["files"].as_array().unwrap().iter().any(|row| {
        row["path"] == path && row["depth"] == depth && row["via"] == json!([via])
    })
}

#[test]
fn graphql_conditional_loads_expand_nested_imports() {
    let fixture = crate::saved_fixture::materialize("test-plan", "graphql-conditional");
    for (source, kind) in [
        ("src/require.ts", "conditional-require"),
        ("src/dynamic.ts", "conditional-dynamic-import"),
    ] {
        let result = report(fixture.path(), &["dependencies", source]);
        assert_eq!(
            paths(&result),
            ["src/fields.graphql", "src/query.graphql"],
            "{result}"
        );
        assert!(
            result["files"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| { row["path"] == "src/query.graphql" && row["via"] == json!([kind]) }),
            "{result}"
        );
    }
    let reverse = report(fixture.path(), &["dependents", "src/fields.graphql"]);
    assert_eq!(
        paths(&reverse),
        ["src/dynamic.ts", "src/query.graphql", "src/require.ts"],
        "{reverse}"
    );
    assert!(has_edge(&reverse, "src/query.graphql", 1, "asset"), "{reverse}");
    assert!(has_edge(&reverse, "src/require.ts", 2, "conditional-require"), "{reverse}");
    assert!(
        has_edge(&reverse, "src/dynamic.ts", 2, "conditional-dynamic-import"),
        "{reverse}"
    );
    let asset_only = report(
        fixture.path(),
        &["dependents", "src/fields.graphql", "--relationship", "asset"],
    );
    assert_eq!(paths(&asset_only), ["src/query.graphql"], "{asset_only}");
    assert!(has_edge(&asset_only, "src/query.graphql", 1, "asset"), "{asset_only}");
    assert_eq!(asset_only["diagnostics"], json!([]), "{asset_only}");
}

#[test]
fn graphql_conditional_require_expands_under_asset_relationship() {
    let fixture = crate::saved_fixture::materialize("test-plan", "graphql-conditional");
    std::fs::remove_file(fixture.path().join("src/dynamic.ts")).unwrap();
    let asset_only = report(
        fixture.path(),
        &["dependents", "src/fields.graphql", "--relationship", "asset"],
    );
    assert_eq!(paths(&asset_only), ["src/query.graphql"], "{asset_only}");
    assert!(has_edge(&asset_only, "src/query.graphql", 1, "asset"), "{asset_only}");
    assert_eq!(asset_only["diagnostics"], json!([]), "{asset_only}");
    let unfiltered = report(fixture.path(), &["dependents", "src/fields.graphql"]);
    assert_eq!(
        paths(&unfiltered),
        ["src/query.graphql", "src/require.ts"],
        "{unfiltered}"
    );
    assert!(has_edge(&unfiltered, "src/query.graphql", 1, "asset"), "{unfiltered}");
    assert!(
        has_edge(&unfiltered, "src/require.ts", 2, "conditional-require"),
        "{unfiltered}"
    );
}

#[test]
fn graphql_conditional_dynamic_import_expands_under_asset_relationship() {
    let fixture = crate::saved_fixture::materialize("test-plan", "graphql-conditional");
    std::fs::remove_file(fixture.path().join("src/require.ts")).unwrap();
    let asset_only = report(
        fixture.path(),
        &["dependents", "src/fields.graphql", "--relationship", "asset"],
    );
    assert_eq!(paths(&asset_only), ["src/query.graphql"], "{asset_only}");
    assert!(has_edge(&asset_only, "src/query.graphql", 1, "asset"), "{asset_only}");
    assert_eq!(asset_only["diagnostics"], json!([]), "{asset_only}");
    let unfiltered = report(fixture.path(), &["dependents", "src/fields.graphql"]);
    assert_eq!(
        paths(&unfiltered),
        ["src/dynamic.ts", "src/query.graphql"],
        "{unfiltered}"
    );
    assert!(has_edge(&unfiltered, "src/query.graphql", 1, "asset"), "{unfiltered}");
    assert!(
        has_edge(&unfiltered, "src/dynamic.ts", 2, "conditional-dynamic-import"),
        "{unfiltered}"
    );
}

#[test]
fn graphql_workspace_static_import_expands_in_both_modes() {
    let fixture = crate::saved_fixture::materialize("test-plan", "graphql-workspace");
    let root = fixture.path();
    std::fs::remove_file(root.join("packages/app/src/require.ts")).unwrap();
    std::fs::remove_file(root.join("packages/app/src/dynamic.ts")).unwrap();
    let forward = report(root, &["dependencies", "packages/app/src/static.ts"]);
    assert_eq!(
        paths(&forward),
        [
            "packages/gql/src/fields.graphql",
            "packages/gql/src/query.graphql"
        ],
        "{forward}"
    );
    let unfiltered = report(root, &["dependents", "packages/gql/src/fields.graphql"]);
    assert_eq!(
        paths(&unfiltered),
        [
            "packages/app/src/static.ts",
            "packages/gql/src/query.graphql"
        ],
        "{unfiltered}"
    );
    assert!(
        has_edge(&unfiltered, "packages/gql/src/query.graphql", 1, "asset"),
        "{unfiltered}"
    );
    assert!(
        has_edge(&unfiltered, "packages/app/src/static.ts", 2, "workspace"),
        "{unfiltered}"
    );
    let asset_only = report(
        root,
        &[
            "dependents",
            "packages/gql/src/fields.graphql",
            "--relationship",
            "asset",
        ],
    );
    assert_eq!(
        paths(&asset_only),
        ["packages/gql/src/query.graphql"],
        "{asset_only}"
    );
    assert!(
        has_edge(&asset_only, "packages/gql/src/query.graphql", 1, "asset"),
        "{asset_only}"
    );
    assert_eq!(asset_only["diagnostics"], json!([]), "{asset_only}");
}

#[test]
fn graphql_workspace_conditional_require_expands_in_both_modes() {
    let fixture = crate::saved_fixture::materialize("test-plan", "graphql-workspace");
    let root = fixture.path();
    std::fs::remove_file(root.join("packages/app/src/static.ts")).unwrap();
    std::fs::remove_file(root.join("packages/app/src/dynamic.ts")).unwrap();
    let asset_only = report(
        root,
        &[
            "dependents",
            "packages/gql/src/fields.graphql",
            "--relationship",
            "asset",
        ],
    );
    assert_eq!(
        paths(&asset_only),
        ["packages/gql/src/query.graphql"],
        "{asset_only}"
    );
    assert!(
        has_edge(&asset_only, "packages/gql/src/query.graphql", 1, "asset"),
        "{asset_only}"
    );
    assert_eq!(asset_only["diagnostics"], json!([]), "{asset_only}");
    let unfiltered = report(root, &["dependents", "packages/gql/src/fields.graphql"]);
    assert_eq!(
        paths(&unfiltered),
        [
            "packages/app/src/require.ts",
            "packages/gql/src/query.graphql"
        ],
        "{unfiltered}"
    );
    assert!(
        has_edge(&unfiltered, "packages/gql/src/query.graphql", 1, "asset"),
        "{unfiltered}"
    );
    assert!(
        has_edge(
            &unfiltered,
            "packages/app/src/require.ts",
            2,
            "conditional-require"
        ),
        "{unfiltered}"
    );
}

#[test]
fn graphql_workspace_conditional_dynamic_import_expands_in_both_modes() {
    let fixture = crate::saved_fixture::materialize("test-plan", "graphql-workspace");
    let root = fixture.path();
    std::fs::remove_file(root.join("packages/app/src/static.ts")).unwrap();
    std::fs::remove_file(root.join("packages/app/src/require.ts")).unwrap();
    let asset_only = report(
        root,
        &[
            "dependents",
            "packages/gql/src/fields.graphql",
            "--relationship",
            "asset",
        ],
    );
    assert_eq!(
        paths(&asset_only),
        ["packages/gql/src/query.graphql"],
        "{asset_only}"
    );
    assert!(
        has_edge(&asset_only, "packages/gql/src/query.graphql", 1, "asset"),
        "{asset_only}"
    );
    assert_eq!(asset_only["diagnostics"], json!([]), "{asset_only}");
    let unfiltered = report(root, &["dependents", "packages/gql/src/fields.graphql"]);
    assert_eq!(
        paths(&unfiltered),
        [
            "packages/app/src/dynamic.ts",
            "packages/gql/src/query.graphql"
        ],
        "{unfiltered}"
    );
    assert!(
        has_edge(&unfiltered, "packages/gql/src/query.graphql", 1, "asset"),
        "{unfiltered}"
    );
    assert!(
        unfiltered["files"].as_array().unwrap().iter().any(|row| {
            row["path"] == "packages/app/src/dynamic.ts"
                && row["depth"] == 2
                && row["via"]
                    .as_array()
                    .is_some_and(|via| via.iter().any(|v| v == "conditional-dynamic-import"))
        }),
        "{unfiltered}"
    );
}

#[test]
fn graphql_deleted_fragment_keeps_its_tests() {
    let fixture = crate::saved_fixture::materialize("test-plan", "graphql-imports");
    let root = fixture.path();
    let changed = "src/DateTime.graphql";
    crate::git_tracked_rule::git(root, &["init", "-q"]);
    crate::git_tracked_rule::git(root, &["add", "."]);
    std::fs::remove_file(root.join(changed)).unwrap();
    for runner in ["vitest", "jest"] {
        let plan = report(
            root,
            &[
                "tests",
                "plan",
                runner,
                "--full-suite-threshold",
                "off",
                "--changed-file",
                changed,
            ],
        );
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "src/article.test.ts",
            "{plan}"
        );
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
    }
}

#[path = "cli_graphql_package_imports.rs"]
mod package_imports;
