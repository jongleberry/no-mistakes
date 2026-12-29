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
