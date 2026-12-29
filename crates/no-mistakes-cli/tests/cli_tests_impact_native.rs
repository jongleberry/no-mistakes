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
        vec!["plan", "--full-suite-threshold=off", "dotnet", "--changed-file", file],
        vec!["plan", "--full-suite-threshold=off", "--changed-file", file],
        vec!["plan", "--full-suite-threshold=off", "dotnet", "--direct-test-owner", "--changed-file", file],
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
            vec!["plan", "--full-suite-threshold=off", "dotnet", "--changed-file", changed],
            vec!["plan", "--full-suite-threshold=off", "--changed-file", changed],
            vec!["plan", "--full-suite-threshold=off", "dotnet", "--direct-test-owner", "--changed-file", changed],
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
                "plan", "vitest",
                "--full-suite-threshold=off",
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

fn run_cli(root: &Path, config: &Path, without_sdk: bool, args: &[&str]) -> std::process::Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    if without_sdk {
        cmd.env("PATH", "");
    }
    cmd.args(args)
        .arg("--root")
        .arg(root)
        .arg("--config")
        .arg(config)
        .output()
        .unwrap()
}

#[test]
fn dotnet_tests_targets_warns_for_owned_files_and_exits_2_when_unowned_file_has_failed_projects() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/dotnet-unreadable-projects");
    let config = root.join("plan.yml");
    let owned = "billing/Tests/InvoicesTests.cs";
    let unowned = "missing/Tests/MissingTests.cs";
    let failed_projects = [
        "missing/Missing.csproj",
        "unreadable/Unreadable.csproj",
        "invalid/Invalid.csproj",
        "unrecognized/Unrecognized.csproj",
    ];

    for without_sdk in [true, false] {
        if !without_sdk && Command::new("dotnet").arg("--version").output().is_err() {
            continue;
        }
        let json_out = run_cli(
            &root,
            &config,
            without_sdk,
            &["tests", "targets", "dotnet", owned, "--format", "json"],
        );
        assert!(
            json_out.status.success(),
            "{}",
            String::from_utf8_lossy(&json_out.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&json_out.stdout).unwrap();
        assert_eq!(report["tests"][0]["testFile"], owned);
        assert!(!report["tests"][0]["targets"].as_array().unwrap().is_empty());
        let warnings = report["warnings"].as_array().unwrap();
        for project in failed_projects {
            assert!(
                warnings
                    .iter()
                    .any(|w| w["type"] == "dotnet-msbuild-fallback" && w["file"] == project),
                "missing {project} in {warnings:?}"
            );
        }

        let human_out = run_cli(
            &root,
            &config,
            without_sdk,
            &["tests", "targets", "dotnet", owned, "--format", "human"],
        );
        assert!(human_out.status.success());
        let human_stdout = String::from_utf8_lossy(&human_out.stdout);
        assert!(human_stdout.contains(owned), "{human_stdout}");
        for project in failed_projects {
            assert!(human_stdout.contains(project), "{project}: {human_stdout}");
        }

        for (format, expected_stdout) in [
            ("commands", "dotnet test billing/Billing.csproj"),
            ("paths", owned),
        ] {
            let out = run_cli(
                &root,
                &config,
                without_sdk,
                &["tests", "targets", "dotnet", owned, "--format", format],
            );
            assert!(
                out.status.success(),
                "{format}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            assert!(String::from_utf8_lossy(&out.stdout).contains(expected_stdout));
            let stderr = String::from_utf8_lossy(&out.stderr);
            for project in failed_projects {
                assert!(stderr.contains(project), "{format} {project}: {stderr}");
            }
        }

        for files in [vec![unowned], vec![owned, unowned]] {
            for format in ["json", "human", "commands", "paths"] {
                let mut args = vec!["tests", "targets", "dotnet"];
                args.extend(&files);
                args.extend(["--format", format]);
                let out = run_cli(&root, &config, without_sdk, &args);
                assert_eq!(out.status.code(), Some(2), "{files:?} {format}");
                assert!(out.stdout.is_empty(), "{files:?} {format}");
                let stderr = String::from_utf8_lossy(&out.stderr);
                assert!(
                    stderr.contains("`missing/Tests/MissingTests.cs`"),
                    "{stderr}"
                );
                assert!(
                    !stderr.contains("`billing/Tests/InvoicesTests.cs`"),
                    "{stderr}"
                );
                assert!(
                    !stderr.contains("not owned by a dotnet test project"),
                    "{stderr}"
                );
                for project in failed_projects {
                    assert!(stderr.contains(project), "{project}: {stderr}");
                }
            }
        }
    }

    if Command::new("dotnet").arg("--version").output().is_ok() {
        let clean_cfg = root.join("clean-targets.yml");
        let clean_json = run_cli(
            &root,
            &clean_cfg,
            false,
            &["tests", "targets", "dotnet", unowned, "--format", "json"],
        );
        assert!(clean_json.status.success());
        let report: serde_json::Value = serde_json::from_slice(&clean_json.stdout).unwrap();
        assert_eq!(report["warnings"][0]["type"], "unmatched-test");
        assert!(report["warnings"][0]["message"]
            .as_str()
            .unwrap()
            .contains("not owned by a dotnet test project"));
        let clean_cmds = run_cli(
            &root,
            &clean_cfg,
            false,
            &[
                "tests", "targets", "dotnet", unowned, "--format", "commands",
            ],
        );
        assert_eq!(clean_cmds.status.code(), Some(2));
    }
}

#[test]
fn dotnet_file_name_fallback_is_not_an_owner_beside_a_failed_project() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/dotnet-unreadable-projects");
    let file = "missing/Tests/MissingTests.cs";
    let args = ["tests", "targets", "dotnet", file, "--format", "json"];
    let failed = run_cli(&root, &root.join("missing.yml"), true, &args);
    assert_eq!(failed.status.code(), Some(2));
    let clean = run_cli(&root, &root.join("fallback-targets.yml"), true, &args);
    assert!(clean.status.success());
}

#[test]
fn dotnet_other_discovery_callers_never_drop_project_failures_silently() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/dotnet-unreadable-projects");
    let config = root.join("plan.yml");
    let changed = "billing/Routes/InvoicesController.cs";
    let test_file = "billing/Tests/InvoicesTests.cs";

    let impacted_json = run_cli(
        &root,
        &config,
        true,
        &["impacted-checks", changed, "--format", "json"],
    );
    assert!(impacted_json.status.success());
    let impacted: serde_json::Value = serde_json::from_slice(&impacted_json.stdout).unwrap();
    assert!(impacted["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["name"] == "dotnet"));
    assert!(impacted["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["file"] == "missing/Missing.csproj"));

    for args in [
        vec!["impacted-checks", changed, "--format", "paths"],
        vec![
            "tests",
            "plan", "dotnet",
            "--full-suite-threshold=off",
            "--changed-file",
            changed,
            "--format",
            "commands",
        ],
        vec!["tests", "impact", changed, "--format", "paths"],
    ] {
        let out = run_cli(&root, &config, true, &args);
        assert!(out.status.success(), "{args:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("missing/Missing.csproj"),
            "{args:?}: {stderr}"
        );
    }

    let why = |test: &str| {
        let args = [
            "tests", "why", test, "--changed", changed, "--format", "json",
        ];
        run_cli(&root, &config, true, &args)
    };
    let found = why(test_file);
    assert!(found.status.success());
    let paths: serde_json::Value = serde_json::from_slice(&found.stdout).unwrap();
    let reason = paths[changed][0]["fallback_reason"].as_str().unwrap();
    assert!(reason.contains("missing/Missing.csproj"), "{reason}");
    let lost = why("missing/Tests/MissingTests.cs");
    assert_eq!(lost.status.code(), Some(2));
    let why_err = String::from_utf8_lossy(&lost.stderr);
    assert!(why_err.contains("missing/Missing.csproj"), "{why_err}");
}

#[test]
fn malformed_directory_build_props_without_sdk_is_reported_once_with_affected_projects() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/dotnet-broken-build-props");
    let config = root.join("plan.yml");
    let changed = "billing/Routes/InvoicesController.cs";
    let test_file = "billing/Tests/InvoicesTests.cs";

    for args in [
        vec![
            "tests", "targets", "dotnet", test_file, "--format", "json",
        ],
        vec![
            "tests",
            "plan",
            "dotnet",
            "--changed-file",
            changed,
            "--format",
            "json",
        ],
        vec!["tests", "impact", changed, "--format", "json"],
        vec!["impacted-checks", changed, "--format", "json"],
    ] {
        let out = run_cli(&root, &config, true, &args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let warnings: Vec<_> = json["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| w["type"] == "dotnet-msbuild-fallback")
            .collect();
        let props: Vec<_> = warnings
            .iter()
            .filter(|w| w["file"] == "Directory.Build.props")
            .collect();
        assert_eq!(props.len(), 1, "{args:?}: {warnings:?}");
        let msg = props[0]["message"].as_str().unwrap();
        assert!(
            msg.contains(
                "imported MSBuild file `Directory.Build.props` has invalid MSBuild XML"
            ),
            "{msg}"
        );
        assert!(
            msg.contains("(affects billing/Billing.csproj, ledger/Ledger.csproj)"),
            "{msg}"
        );
        assert!(
            warnings
                .iter()
                .all(|w| w["file"] != "billing/Billing.csproj"
                    && w["file"] != "ledger/Ledger.csproj"),
            "projects must not be blamed for imported XML: {warnings:?}"
        );
    }

    let deps = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", "")
        .args([
            "dependencies",
            changed,
            "--relationship",
            "dotnet",
            "--format",
            "json",
            "--root",
        ])
        .arg(&root)
        .output()
        .unwrap();
    assert!(
        deps.status.success(),
        "{}",
        String::from_utf8_lossy(&deps.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&deps.stdout).unwrap();
    let diagnostics = report["diagnostics"].as_array().unwrap();
    let props: Vec<_> = diagnostics
        .iter()
        .filter(|d| d["file"] == "Directory.Build.props")
        .collect();
    assert_eq!(props.len(), 1, "{diagnostics:?}");
    assert!(props[0]["detail"]
        .as_str()
        .unwrap()
        .contains("(affects billing/Billing.csproj, ledger/Ledger.csproj)"));
}
