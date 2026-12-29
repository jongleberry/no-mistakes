use super::{run, stdout};
use serde_json::{json, Value};
use std::path::Path;

fn render(extra: &[&str]) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/unaccounted");
    let mut args = vec![
        "tests",
        "plan", "dotnet",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "src/Clock.cs",
        "--changed-file",
        "src/Page.xaml",
    ];
    args.extend_from_slice(extra);
    let output = run(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    stdout(&output)
}

fn plan(extra: &[&str]) -> Value {
    let mut args = vec!["--format", "json"];
    args.extend_from_slice(extra);
    serde_json::from_str(&render(&args)).unwrap()
}

#[test]
fn asset_gap_is_visible_without_widening() {
    let report = plan(&["--include-comment"]);
    assert_eq!(
        report["unaccounted_changed_files"],
        json!(["src/Page.xaml"])
    );
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(report["selected_tests"].as_array().unwrap().len(), 1);
    assert!(report["comment"]
        .as_str()
        .unwrap()
        .contains("⚠️ No selected test"));
    assert_eq!(render(&["--format", "paths"]).trim(), "tests/ClockTests.cs");
    insta::assert_snapshot!(render(&["--format", "explain"]));
}

#[test]
fn mapped_asset_has_a_real_reason() {
    let report = plan(&["--config", "mapped.yml"]);
    assert!(report.get("unaccounted_changed_files").is_none());
    let reason = &report["selected_tests"][1]["reasons"][0];
    assert_eq!(reason["changed_file"], "src/Page.xaml");
    assert_eq!(reason["via"][0], "configured-trigger");
}

#[test]
fn optional_fallback_preserves_evidence_and_respects_scope() {
    let report = plan(&["--environment", "ci"]);
    assert_eq!(
        report["unaccounted_changed_files"],
        json!(["src/Page.xaml"])
    );
    assert_eq!(report["fallback_triggered"], true);
    assert!(report["fallback_reason"]
        .as_str()
        .unwrap()
        .contains("src/Page.xaml"));
    assert_eq!(
        report["selected_tests"][0]["reasons"][0]["changed_file"],
        "src/Clock.cs"
    );
    assert_eq!(
        report["groups"][1]["selected"],
        json!(["views/PageTests.cs"])
    );
    assert_eq!(report["execution_targets"].as_array().unwrap().len(), 2);
    let scoped = plan(&["--environment", "ci", "--include-glob", "views/**"]);
    assert_eq!(scoped["unaccounted_changed_files"], scoped["changed_files"]);
    assert_eq!(scoped["selected_tests"].as_array().unwrap().len(), 1);
    assert_eq!(
        scoped["selected_tests"][0]["test_file"],
        "views/PageTests.cs"
    );
}
