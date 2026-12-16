// no-mistakes-disable-file test-correspondence: exercises the compiled CLI against a saved workspace
use crate::gitignore_fixture;
use serde_json::{json, Value};

#[test]
fn json_asset_ordered_alias_failures_and_reverse_patterns() {
    let fixture =
        gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/node-condition");
    let root = fixture.path();
    let catalog = root.join("catalog");
    std::fs::copy(
        catalog.join("ordered-manifest.txt"),
        catalog.join("package.json"),
    )
    .unwrap();
    let query = |command: &str, file: &str, status: i32| {
        let output = super::super::fixture_command(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(root)
            .args([command, file, "--root", ".", "--format", "json"])
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(status),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let mut reports = serde_json::Map::new();
    for op in ["import", "require"] {
        let file = format!("catalog/{op}.ts");
        std::fs::copy(catalog.join(format!("{op}-review.txt")), root.join(&file)).unwrap();
        let report = query("resolve-check", &file, 1);
        assert_eq!(
            report["unresolved"],
            json!(["#blocked", "#invalid", "#denied/test"])
        );
        for row in report["imports"].as_array().unwrap() {
            match row["specifier"].as_str().unwrap() {
                "#sync" | "#addons" | "#escaped" => {
                    assert_eq!(row["resolved"], "catalog/normalize.ts")
                }
                "@fixture/dual-catalog/specific/x" => {
                    assert_eq!(row["resolved"], "catalog/unrelated.ts")
                }
                _ => assert_eq!(row["status"], "unresolved"),
            }
        }
        reports.insert(op.to_owned(), report);
    }
    let reverse = query("importers", "catalog/normalize.ts", 0);
    assert_eq!(reverse["directImporters"], json!(["catalog/import.ts"]));
    reports.insert("reverse".to_owned(), reverse);
    insta::assert_snapshot!(
        "ordered_aliases",
        serde_json::to_string_pretty(&reports).unwrap()
    );
}

#[test]
fn json_asset_ordered_url_conversion_cannot_retry_another_entry() {
    let fixture =
        gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/node-condition");
    let root = fixture.path();
    let catalog = root.join("catalog");
    std::fs::copy(
        catalog.join("url-manifest.txt"),
        catalog.join("package.json"),
    )
    .unwrap();
    std::fs::copy(catalog.join("url-probe.txt"), catalog.join("probe.ts")).unwrap();
    let output = super::super::fixture_command(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(root)
        .args([
            "resolve-check",
            "catalog/probe.ts",
            "--root",
            ".",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["unresolved"],
        json!(["@fixture/dual-catalog", "@fixture/dual-catalog/encoded"])
    );
    assert_eq!(report["imports"][0]["resolved"], "catalog/normalize.ts");
    assert_eq!(report["imports"][1]["status"], "unresolved");
    assert_eq!(
        report["imports"][2]["resolved"],
        "catalog/dist-probe/feature.ts"
    );
    insta::assert_snapshot!(
        "ordered_urls",
        serde_json::to_string_pretty(&report).unwrap()
    );
}
