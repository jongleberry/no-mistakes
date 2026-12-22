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

#[test]
fn dotnet_plans_and_impact_report_missing_unreadable_and_invalid_projects() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/dotnet-unreadable-projects");
    let changed = "billing/Routes/InvoicesController.cs";
    let expected_test = "billing/Tests/InvoicesTests.cs";
    let config = root.join("plan.yml");
    for without_sdk in [false, true] {
        if !without_sdk && Command::new("dotnet").arg("--version").output().is_err() {
            continue;
        }
        for args in [
            vec!["impact", changed],
            vec!["plan", "dotnet", "--changed-file", changed],
            vec!["plan", "--changed-file", changed],
            vec!["plan", "dotnet", "--direct-test-owner", "--changed-file", changed],
        ] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
            if without_sdk {
                cmd.env("PATH", "");
            }
            let output = cmd
                .arg("tests")
                .args(&args)
                .arg("--root")
                .arg(&root)
                .arg("--config")
                .arg(&config)
                .arg("--json")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "sdk={} {args:?} {}",
                !without_sdk,
                String::from_utf8_lossy(&output.stderr)
            );
            let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(
                plan["selected_tests"][0]["test_file"], expected_test,
                "sdk={} {args:?} {plan}",
                !without_sdk
            );
            assert_eq!(plan["fallback_triggered"], false);
            assert!(plan["fallback_reason"].is_null());
            let warnings: Vec<_> = plan["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|w| w["type"] == "dotnet-msbuild-fallback")
                .collect();
            for (project_file, needle) in [
                ("missing/Missing.csproj", "could not be read"),
                ("unreadable/Unreadable.csproj", "invalid utf-8"),
                (
                    "invalid/Invalid.csproj",
                    if without_sdk { "invalid MSBuild XML" } else { "MSB4" },
                ),
                (
                    "unrecognized/Unrecognized.csproj",
                    if without_sdk { "is not `<Project>`" } else { "MSB4" },
                ),
            ] {
                let found = warnings
                    .iter()
                    .find(|w| w["file"] == project_file)
                    .unwrap_or_else(|| panic!("missing {project_file} in {warnings:?}"));
                assert!(
                    found["message"].as_str().unwrap().contains(needle),
                    "{project_file}: {found}"
                );
            }
        }
        let vitest = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "tests",
                "plan",
                "vitest",
                "--changed-file",
                "web/routes/status.ts",
                "--root",
            ])
            .arg(&root)
            .arg("--config")
            .arg(&config)
            .arg("--json")
            .output()
            .unwrap();
        assert!(vitest.status.success());
        let vitest_plan: serde_json::Value = serde_json::from_slice(&vitest.stdout).unwrap();
        assert!(vitest_plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|w| w["type"] != "dotnet-msbuild-fallback"));
    }
}
