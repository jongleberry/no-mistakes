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
    assert_eq!(paths(&forward), ["src/fragment.graphql", "src/query.graphql"], "{forward}");
    let diagnostics = forward["diagnostics"].as_array().unwrap();
    for detail in [
        "Unresolved GraphQL import: ./missing.graphql",
        "Computed GraphQL import",
        "dynamicDocument",
        "Invalid GraphQL import",
        "unterminated",
    ] {
        assert!(
            diagnostics.iter().any(|gap| gap["file"] == "src/query.graphql"
                && gap["detail"].as_str().is_some_and(|text| text.contains(detail))),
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
