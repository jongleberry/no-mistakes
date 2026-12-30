use super::{run, stdout};
use serde_json::{json, Value};
use std::path::Path;

fn render(extra: &[&str]) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/unaccounted");
    let mut args = vec![
        "tests",
        "plan",
        "dotnet",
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

#[test]
fn copied_data_selects_only_the_copying_project_and_warns_once_per_input() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/dotnet-copied-data");
    for changed in [
        "suite/data/tea.json",
        "coffee.json",
        "suite/data/glob/nested/oolong.json",
        "linked/nested/chai.json",
        "linked/excluded/nested/mint.json",
        "suite/data/unused.json",
    ] {
        let output = run(&[
            "tests",
            "plan",
            "dotnet",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed,
            "--full-suite-threshold=off",
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = report["selected_tests"].as_array().unwrap();
        let warnings: Vec<_> = report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|warning| warning["type"] == "unaccounted-change")
            .collect();
        assert_eq!(report["fallback_triggered"], false);
        if changed == "suite/data/unused.json" || changed == "linked/excluded/nested/mint.json" {
            assert!(selected.is_empty() && warnings.is_empty(), "{report}");
            continue;
        }
        assert_eq!(selected.len(), 2, "{report}");
        assert_eq!(selected[0]["test_file"], "suite/MenuTests.cs");
        assert_eq!(selected[1]["test_file"], "suite/PriceTests.cs");
        assert_eq!(warnings.len(), 1, "{report}");
        assert_eq!(warnings[0]["file"], changed);
        assert!(warnings[0]["message"].as_str().unwrap().contains(changed));
    }
}

#[test]
fn deleted_copied_data_selects_only_the_matching_project() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/dotnet-copied-data");
    let output = run(&[
        "tests",
        "plan",
        "dotnet",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        root.join("deleted.diff").to_str().unwrap(),
        "--full-suite-threshold=off",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["fallback_triggered"], false);
    let selected: Vec<_> = report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        selected,
        ["suite/MenuTests.cs", "suite/PriceTests.cs"],
        "{report}"
    );
    let mut copied: Vec<_> = report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning["type"] == "unaccounted-change")
        .map(|warning| warning["file"].as_str().unwrap())
        .collect();
    copied.sort_unstable();
    assert_eq!(
        copied,
        ["retired/nested/last.json", "suite/data/glob/deleted.json"]
    );
    assert_eq!(
        report["unaccounted_changed_files"],
        json!(["retired/excluded/skip.json"])
    );
}
