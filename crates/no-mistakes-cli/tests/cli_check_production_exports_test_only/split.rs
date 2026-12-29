use super::{Command, RULE};
use serde_json::Value;

fn query(args: &[&str]) -> Value {
    let root = crate::check_json_snapshot::rules_path(RULE, "fixture", "separate-namespaces");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .arg("--root")
        .arg(root)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn split_exports_forward_only_type_consumers() {
    let report = query(&[
        "symbols",
        "src/types.ts",
        "--mode",
        "signature-impact",
        "--symbol",
        "Label",
    ]);
    let callers = report["productionCallers"].as_array().unwrap();
    let exports = report["exports"].as_array().unwrap();
    for (name, symbol) in [
        ("named", "Label"),
        ("alias", "Caption"),
        ("default-name", "default"),
    ] {
        let path = format!("src/{name}.ts");
        assert!(
            exports
                .iter()
                .any(|row| row["file"] == path && row["symbol"] == symbol),
            "{report}"
        );
        let consumer = format!("src/use-{name}.ts");
        assert!(
            callers.iter().any(|row| row["file"] == consumer),
            "{report}"
        );
    }
    for name in [
        "named",
        "alias",
        "default-name",
        "default-function",
        "view",
        "calls",
    ] {
        let file = format!("tests/{name}.ts");
        assert!(!callers.iter().any(|row| row["file"] == file), "{report}");
    }
    assert_eq!(report["testCallers"], serde_json::json!([]), "{report}");
}

#[test]
fn split_exports_have_one_row_per_specifier() {
    for name in ["named", "alias", "default-name"] {
        let path = format!("src/{name}.ts");
        for (command, rows) in [("exports-of", "exports"), ("dead-exports", "results")] {
            let report = query(&[command, &path]);
            assert_eq!(report[rows].as_array().unwrap().len(), 1, "{report}");
        }
        let report = query(&["symbols", &path]);
        assert_eq!(
            report["files"][0]["exports"].as_array().unwrap().len(),
            1,
            "{report}"
        );
    }
}

fn impact(file: &str, symbol: &str) -> Value {
    let root = fixture("split-impact");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "symbols",
            file,
            "--mode",
            "signature-impact",
            "--symbol",
            symbol,
            "--root",
        ])
        .arg(root)
        .args(["--format", "json"])
        .output()
        .unwrap();
    serde_json::from_slice(&output.stdout).unwrap()
}

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis")
        .join(name)
        .join("fixture")
        .canonicalize()
        .unwrap()
}

fn contains(report: &Value, section: &str, file: &str) -> bool {
    report[section]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["file"] == file)
}

#[test]
fn split_review_unrelated_helper_keeps_callers_and_tests() {
    let report = impact("helper.ts", "helper");
    for file in ["view.ts", "caller.ts"] {
        assert!(contains(&report, "productionCallers", file), "{report}");
    }
    for section in ["testCallers", "suggestedTests"] {
        assert!(contains(&report, section, "caller.test.ts"), "{report}");
    }
    assert_eq!(report["unanalyzed"], serde_json::json!([]));
}

#[test]
fn split_review_type_usage_matrix() {
    let report = impact("types.ts", "Label");
    let has = |file: &str| contains(&report, "productionCallers", file);
    for name in ["named", "alias", "default"] {
        for mode in ["typed", "plain", "type-barrel", "value-barrel"] {
            let file = format!("{name}-{mode}-use.ts");
            assert!(has(&file), "{file}: {report}");
        }
        assert!(!has(&format!("{name}-call-use.ts")), "{report}");
        assert!(has(&format!("{name}-downstream.ts")), "{report}");
        assert!(
            contains(&report, "exports", &format!("{name}-value-barrel.ts")),
            "{report}"
        );
    }
    assert!(has("local-annotation.ts"), "{report}");
    assert!(has("unknown.ts"), "{report}");
    assert!(contains(&report, "unanalyzed", "unknown.ts"), "{report}");
    assert_eq!(
        report["unanalyzed"].as_array().unwrap().len(),
        1,
        "{report}"
    );
}

#[test]
fn split_review_unique_exports_reports_a_distinct_type_origin() {
    let root = fixture("unique-exports-split-clash");
    crate::check_json_snapshot::assert_saved_fixture(
        "unique_exports_split_clash",
        &[("aliased_type", root.clone(), root.join(".no-mistakes.yml"))],
    );
}
