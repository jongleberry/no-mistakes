use super::*;

#[path = "check_partial_graph_consumers.rs"]
mod graph_consumers;

#[test]
fn async_check_report_retains_findings_with_incomplete_consumers() {
    for fixture in ["partial-source", "partial-playwright"] {
        let report: serde_json::Value = serde_json::from_str(
            &check_json_impl(json!({"root": static_check_fixture(fixture)})).unwrap(),
        )
        .unwrap();
        assert!(!report["incomplete"].as_array().unwrap().is_empty());
        assert!(report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| { finding["rule"] == "no-empty-or-comments-only-files" }));
    }
}

#[test]
fn check_report_omits_incomplete_for_successful_prerequisites() {
    let root = static_check_fixture("partial-source");
    let report: serde_json::Value = serde_json::from_str(
        &check_json_impl(json!({"root": root, "config": root.join("valid.yml")})).unwrap(),
    )
    .unwrap();
    assert!(report.get("incomplete").is_none(), "{report}");
}

#[test]
fn foreign_receiver_budget_failure_preserves_file_and_programmatic_parity() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/foreign-receiver-work-budget/fixture");
    let report: serde_json::Value = serde_json::from_str(
        &check_json_impl(json!({"root": root, "config": root.join("independent-config.yml")}))
            .unwrap(),
    )
    .unwrap();
    let analyzed =
        crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "config": root.join("independent-config.yml"),
                "reports": [{"type": "check"}]
            })
            .to_string(),
        ))
        .unwrap();
    let analyzed: serde_json::Value = serde_json::from_str(&analyzed).unwrap();
    assert_eq!(report, analyzed["reports"][0]["result"]);
    let analyze = |reports: Vec<serde_json::Value>| {
        let raw = crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "config": root.join("independent-config.yml"),
                "reports": reports
            })
            .to_string(),
        ))
        .unwrap();
        serde_json::from_str::<serde_json::Value>(&raw).unwrap()
    };
    for report_type in ["dependencies", "dependents"] {
        let imports = json!({
            "type": report_type,
            "files": ["src/providers.mts"],
            "relationships": ["import"]
        });
        let standalone = analyze(vec![imports.clone()]);
        for reports in [
            vec![json!({"type": "check"}), imports.clone()],
            vec![imports, json!({"type": "check"})],
        ] {
            let mixed = analyze(reports.clone());
            let check_index = usize::from(reports[0]["type"] != "check");
            assert_eq!(report, mixed["reports"][check_index]["result"]);
            assert_eq!(
                standalone["reports"][0]["result"],
                mixed["reports"][1 - check_index]["result"]
            );
        }
    }
    let failures = report["incomplete"].as_array().unwrap();
    assert!(
        failures.iter().any(|failure| {
            failure["consumer"] == "unconstructed-error-class"
                && failure["file"].as_str().is_some_and(|file| {
                    std::path::Path::new(file)
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("shared-")
                })
                && failure["message"].as_str().is_some_and(|message| {
                    message.contains("per-file work budget")
                        && message.contains("narrower analysis root")
                })
        }),
        "{report}"
    );
    assert!(
        !report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| { finding["rule"] == "unconstructed-error-class" }),
        "incomplete value flow cannot prove a finding: {report}"
    );
    assert!(
        report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| { finding["rule"] == "forbidden-lint-suppressions" }),
        "complete same-file source facts must survive: {report}"
    );
    assert!(!failures
        .iter()
        .any(|failure| failure["consumer"] == "forbidden-lint-suppressions"));
}

#[test]
fn msbuild_fallback_preserves_route_findings() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/native")
        .canonicalize()
        .unwrap();
    let report: serde_json::Value = serde_json::from_str(
        &check_json_impl(json!({"root": root, "config": root.join("static-evaluation.yml")}))
            .unwrap(),
    )
    .unwrap();
    let failures = report["incomplete"].as_array().unwrap();
    assert_eq!(failures.len(), 1, "{report}");
    assert!(failures[0].to_string().contains("Static.csproj"));
    assert!(failures[0]["message"]
        .as_str()
        .unwrap()
        .contains("static project analysis"));
    assert!(report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| { row["file"] == "dotnet-api/Routes/OrdersClient.cs" }));
}

#[test]
fn missing_unreadable_and_invalid_dotnet_projects_report_incomplete_and_keep_findings() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/dotnet-unreadable-projects")
        .canonicalize()
        .unwrap();
    for (config_name, expected_file, needle) in [
        ("missing.yml", "missing/Missing.csproj", "could not be read"),
        (
            "unreadable.yml",
            "unreadable/Unreadable.csproj",
            "invalid utf-8",
        ),
        ("invalid.yml", "invalid/Invalid.csproj", "Invalid.csproj"),
        (
            "unrecognized.yml",
            "unrecognized/Unrecognized.csproj",
            "Unrecognized.csproj",
        ),
        (
            "solution-missing.yml",
            "missing/Missing.csproj",
            "could not be read",
        ),
    ] {
        let config = root.join(config_name);
        let report: serde_json::Value = serde_json::from_str(
            &check_json_impl(json!({"root": root, "config": config})).unwrap(),
        )
        .unwrap();
        let batched: serde_json::Value = serde_json::from_str(
            &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
                json!({
                    "root": root,
                    "config": config,
                    "reports": [{"type": "check"}]
                })
                .to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(report, batched["reports"][0]["result"], "{config_name}");
        let failures = report["incomplete"].as_array().unwrap();
        let entry = failures
            .iter()
            .find(|item| {
                item["file"]
                    .as_str()
                    .is_some_and(|f| f.replace('\\', "/") == expected_file)
            })
            .unwrap_or_else(|| panic!("{config_name}: missing {expected_file} in {report}"));
        assert_eq!(entry["consumer"], "dotnet", "{config_name}: {entry}");
        assert!(
            entry["message"].as_str().unwrap().contains(needle),
            "{config_name}: {entry}"
        );
        assert!(
            report["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["file"] == "billing/Routes/InvoicesController.cs"),
            "{config_name}: healthy project findings must survive: {report}"
        );
    }

    let no_dotnet: serde_json::Value = serde_json::from_str(
        &check_json_impl(json!({"root": root, "config": root.join("no-dotnet.yml")})).unwrap(),
    )
    .unwrap();
    assert!(no_dotnet.get("incomplete").is_none(), "{no_dotnet}");
    assert!(no_dotnet["rules"].as_array().unwrap().is_empty());
}

#[test]
fn dotnet_targets_why_and_impacted_checks_preserve_project_load_failures() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/dotnet-unreadable-projects")
        .canonicalize()
        .unwrap();
    let config = root.join("plan.yml");
    let owned = "billing/Tests/InvoicesTests.cs";
    let unowned = "missing/Tests/MissingTests.cs";
    let changed = "billing/Routes/InvoicesController.cs";

    let owned_targets: serde_json::Value = serde_json::from_str(
        &crate::tests_targets_json_impl(json!({
            "root": root,
            "config": config,
            "framework": "dotnet",
            "files": [owned]
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(owned_targets["tests"][0]["testFile"], owned);
    assert!(!owned_targets["tests"][0]["targets"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(owned_targets["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["file"] == "missing/Missing.csproj"));

    let batched_targets: serde_json::Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "config": config,
                "reports": [{
                    "type": "testsTargets",
                    "framework": "dotnet",
                    "files": [owned]
                }]
            })
            .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(owned_targets, batched_targets["reports"][0]["result"]);

    for files in [vec![unowned], vec![owned, unowned]] {
        let err = crate::tests_targets_json_impl(json!({
            "root": root,
            "config": config,
            "framework": "dotnet",
            "files": files
        }))
        .unwrap_err()
        .to_string();
        assert!(err.contains("`missing/Tests/MissingTests.cs`"), "{err}");
        assert!(err.contains("missing/Missing.csproj"), "{err}");
        assert!(!err.contains("not owned by a dotnet test project"), "{err}");
    }

    let why = |test: &str| {
        crate::tests_why_json_impl(json!({
            "root": root,
            "config": config,
            "test": test,
            "changed": changed
        }))
    };
    let found: serde_json::Value = serde_json::from_str(&why(owned).unwrap()).unwrap();
    let reason = found[changed][0]["fallback_reason"].as_str().unwrap();
    assert!(reason.contains("missing/Missing.csproj"), "{reason}");
    let why_err = why(unowned).unwrap_err().to_string();
    assert!(why_err.contains("missing/Missing.csproj"), "{why_err}");

    let impacted: serde_json::Value = serde_json::from_str(
        &crate::impacted_checks_json_impl(json!({
            "root": root,
            "config": config,
            "changedFiles": [changed]
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(impacted["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["file"] == "missing/Missing.csproj"));
}
