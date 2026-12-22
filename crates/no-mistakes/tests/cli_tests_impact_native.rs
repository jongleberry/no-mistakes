use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

fn assert_self_selected(root: &Path, test: &str) {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "tests",
            "impact",
            "--root",
            root.to_str().unwrap(),
            test,
            "--json",
        ])
        .output()
        .expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(plan["selected_tests"][0]["test_file"], test, "{plan:#}");
    assert_eq!(plan["selected_tests"][0]["reasons"][0]["via"][0], "self");
}

#[test]
fn tests_impact_cli_preserves_configured_dotnet_test_projects() {
    assert_self_selected(
        &fixture("dotnet-test-plan"),
        "dotnet-clients/tests/App.Tests/FeedServiceTests.cs",
    );
}

#[test]
fn tests_impact_cli_preserves_configured_swift_test_projects() {
    assert_self_selected(
        &fixture("swift-test-plan"),
        "swift-clients/core/Tests/ExampleCoreTests/APIClientTests.swift",
    );
}

#[test]
fn dotnet_plans_preserve_selection_without_an_sdk() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/dependencies/dotnet-evaluation/broken");
    let file = "Invoice/Invoice.cs";
    for args in [
        vec!["impact", file],
        vec!["plan", "dotnet", "--changed-file", file],
        vec!["plan", "--changed-file", file],
        vec!["plan", "dotnet", "--direct-test-owner", "--changed-file", file],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .env("PATH", "")
            .arg("tests")
            .args(&args)
            .arg("--root")
            .arg(&root)
            .arg("--config")
            .arg(root.join("plan.yml"))
            .arg("--json")
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?} {}", String::from_utf8_lossy(&output.stderr));
        let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(plan["selected_tests"][0]["test_file"], file, "{args:?} {plan}");
        assert_eq!(plan["fallback_triggered"], false);
        assert!(plan["fallback_reason"].is_null());
        let errors: Vec<_> = plan["warnings"].as_array().unwrap().iter()
            .filter(|w| w["type"] == "dotnet-msbuild-fallback").collect();
        assert_eq!(errors.len(), 1, "{args:?} {plan}");
        assert!(errors[0]["message"].as_str().unwrap().contains("Invoice/Invoice.csproj, Receipt/Receipt.csproj"));
    }
}
