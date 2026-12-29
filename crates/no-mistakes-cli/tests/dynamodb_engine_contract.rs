use std::path::PathBuf;
use std::process::Command;

#[test]
fn dynamodb_analyze_cli_projects_facts_from_saved_fixtures() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/ts-pass");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "dynamodb",
            "analyze",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let files = json["files"].as_array().unwrap();
    assert_eq!(files.len(), 3, "{json}");
    assert!(json["operationsCount"].as_u64().unwrap() >= 6, "{json}");

    let rust_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/rust-fail");
    let human = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "dynamodb",
            "analyze",
            "--root",
            rust_root.to_str().unwrap(),
            "--include",
            "src/*.rs",
            "--exclude",
            "target/**",
            "--custom-wrapper",
            "customDynamoExec",
            "--format",
            "human",
        ])
        .output()
        .unwrap();
    assert!(
        human.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&human.stderr)
    );
    let stdout = String::from_utf8_lossy(&human.stdout);
    assert!(stdout.contains("Scan"), "{stdout}");
    assert!(stdout.contains("src/lib.rs"), "{stdout}");

    for fmt in ["yml", "paths"] {
        let out = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "--lock-timeout",
                "0",
                "dynamodb",
                "analyze",
                "--root",
                rust_root.to_str().unwrap(),
                "--format",
                fmt,
            ])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{fmt}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(String::from_utf8_lossy(&out.stdout).contains("src/lib.rs"));
    }

    let extra_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/coverage-extra");
    let check_extra = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "check",
            "--root",
            extra_root.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let extra_json: serde_json::Value = serde_json::from_slice(&check_extra.stdout).unwrap();
    let rules = extra_json["rules"].as_array().unwrap();
    assert!(!rules.is_empty(), "{extra_json}");
    assert!(rules.iter().any(|r| {
        r["message"]
            .as_str()
            .is_some_and(|m| m.contains("Custom DynamoDB notice"))
    }));
}

#[test]
fn dynamodb_budgets_cli_evaluates_sanitized_metrics_and_rejects_raw_items() {
    let faults_pass = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-budgets/fixture/faults-pass");
    let ok = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "dynamodb",
            "budgets",
            "--root",
            faults_pass.to_str().unwrap(),
            "--metrics",
            "metrics/faults.json",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&ok.stdout).unwrap();
    assert_eq!(json["violations"], serde_json::json!([]));

    let faults_fail = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-budgets/fixture/faults-fail");
    for fmt in ["human", "yml", "paths"] {
        let out = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "--lock-timeout",
                "0",
                "dynamodb",
                "budgets",
                "--root",
                faults_fail.to_str().unwrap(),
                "--metrics",
                "metrics/faults.json",
                "--format",
                fmt,
            ])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1), "{fmt}");
    }

    let raw_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-budgets/fixture/sanitization-reject");
    let bad = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "dynamodb",
            "budgets",
            "--root",
            raw_root.to_str().unwrap(),
            "--metrics",
            "metrics/raw.json",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn dynamodb_budgets_renders_violations_before_exiting_unsuccessfully() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/dynamodb-budget-output");
    let render = |flags: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--lock-timeout", "0", "dynamodb", "budgets", "--root"])
            .arg(&root)
            .args(["--metrics", "metrics.json"])
            .args(flags)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(1),
            "{flags:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };

    let human = render(&["--format", "human"]);
    assert!(human.contains("1 scenario(s), 1 violation(s)"), "{human}");
    assert!(human.contains("[checkout] lost-updates:"), "{human}");
    assert_eq!(render(&["--format", "paths"]).trim(), "metrics.json");

    let json: serde_json::Value = serde_json::from_str(&render(&["--json"])).unwrap();
    assert_eq!(json["violations"][0]["target"], "lost-updates");
    assert_eq!(json["violations"][0]["scenario"], "checkout");
    let yaml: serde_json::Value = serde_yaml::from_str(&render(&["--format", "yml"])).unwrap();
    assert_eq!(yaml, json);
}

#[test]
fn dynamodb_budgets_project_scope_exclusions_and_discovery_contracts() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-budgets");
    let run_check = |root: &PathBuf, cfg: &PathBuf| -> (i32, serde_json::Value) {
        let out = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "--lock-timeout",
                "0",
                "check",
                "--root",
                root.to_str().unwrap(),
                "--config",
                cfg.to_str().unwrap(),
                "--format",
                "json",
            ])
            .output()
            .unwrap();
        let code = out.status.code().unwrap_or(-1);
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        (code, json)
    };

    let scope_root = base.join("fixture/project-scope");
    let (included, report) = run_check(&scope_root, &scope_root.join("project-include.yml"));
    assert_eq!(included, 1, "{report}");
    assert_eq!(report["rules"][0]["target"], "unbounded-fault-retry");
    assert_eq!(
        report["rules"][0]["file"],
        "apps/orders/metrics/faults.json"
    );
    let (excl_code, excl_json) = run_check(&scope_root, &scope_root.join("project-exclude.yml"));
    assert_eq!(excl_code, 0, "{excl_json}");
    assert_eq!(excl_json["rules"], serde_json::json!([]));

    let (oos_code, oos_json) = run_check(&scope_root, &scope_root.join("out-of-scope.yml"));
    assert_ne!(oos_code, 0, "{oos_json}");
    assert!(oos_json["rules"].as_array().is_some_and(|r| {
        r.iter()
            .any(|f| f["target"].as_str() == Some("missing-fault-scenario"))
    }));

    let cost_root = base.join("fixture/cost-amplification");
    let (exp_code, exp_json) = run_check(
        &cost_root,
        &base.join("configs/explicit-overrides-include.yml"),
    );
    assert_ne!(exp_code, 0, "{exp_json}");
    assert!(exp_json["rules"].as_array().is_some_and(|r| {
        r.iter()
            .any(|f| f["target"].as_str() == Some("budget-requests"))
    }));

    let (raw_code, raw_json) = run_check(
        &base.join("fixture/sanitization-reject"),
        &base.join("configs/raw-advise-faults.yml"),
    );
    assert_eq!(raw_code, 0, "{raw_json}");
    assert_eq!(raw_json["rules"], serde_json::json!([]));
    assert!(raw_json["advisories"].as_array().is_some_and(|a| {
        a.iter()
            .any(|f| f["target"].as_str() == Some("sanitization-or-parse"))
    }));
}

#[test]
fn dynamodb_finally_keeps_distinct_calls_and_path_alternatives() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/finally");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "dynamodb", "analyze", "--root"])
        .arg(root)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["operationsCount"], 7);
    insta::assert_snapshot!(
        "dynamodb_finally",
        String::from_utf8(output.stdout).unwrap()
    );
}

#[test]
fn dynamodb_analyze_keeps_files_with_only_unverified_sends() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/unresolved");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "dynamodb", "analyze", "--root"])
        .arg(root)
        .args([
            "--include",
            "barrel.ts",
            "--include",
            "factory.rs",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["operationsCount"], 0);
    assert_eq!(
        json["files"][0]["unresolvedSendLines"],
        serde_json::json!([4, 5, 7])
    );
    assert_eq!(
        json["files"][1]["unresolvedSendLines"],
        serde_json::json!([4, 9])
    );
}

#[test]
fn dynamodb_typed_client_is_not_query_input() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/helper-controls");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "dynamodb", "analyze", "--root"])
        .arg(root)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["operationsCount"], 1, "{json}");
    assert_eq!(json["files"].as_array().unwrap().len(), 1);
    let query = &json["files"][0]["operations"][0];
    assert_eq!(query["file"], "query.ts");
    assert_eq!(query["operation"], "query");
    assert_eq!(query["line"], 3);
    assert_eq!(query["table"]["value"], "orders");
}

#[test]
fn dynamodb_filtered_sender_keeps_provider_evidence() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/factory-scope");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "dynamodb", "analyze", "--root"])
        .arg(root)
        .args(["--include", "combined.ts", "--format", "json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["files"].as_array().unwrap().len(), 1);
    assert_eq!(json["files"][0]["file"], "combined.ts");
    assert_eq!(
        json["files"][0]["unresolvedSendLines"],
        serde_json::json!([3])
    );
}

#[test]
fn dynamodb_neutral_sender_resolves_only_the_sdk_factory_pair() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/neutral-factory");
    for filters in [&[][..], &["--include", "sender.ts"][..]] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--lock-timeout", "0", "dynamodb", "analyze", "--root"])
            .arg(&root)
            .args(filters)
            .args(["--format", "json"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(json["operationsCount"], 0, "{json}");
        assert_eq!(json["files"].as_array().unwrap().len(), 1, "{json}");
        let sender = &json["files"][0];
        assert_eq!(sender["file"], "sender.ts");
        assert_eq!(
            sender["unresolvedSendLines"],
            serde_json::json!([2, 16, 19])
        );
    }
}

#[test]
fn dynamodb_api_budgets_validates_inputs_and_applies_budget_overrides() {
    use no_mistakes::dynamodb_api::{budgets, DynamodbBudgetsApiOptions};
    use no_mistakes_dynamodb_engine::budgets::model::DynamoScenarioBudget;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-budgets/fixture/cost-amplification");
    let err = budgets(&DynamodbBudgetsApiOptions {
        root: Some(root.clone()),
        ..Default::default()
    })
    .expect_err("empty metrics should error");
    assert!(err.to_string().contains("metricsPaths"));

    let report = budgets(&DynamodbBudgetsApiOptions {
        root: Some(root),
        metrics_paths: vec![PathBuf::from("metrics/cost.json")],
        budgets: vec![DynamoScenarioBudget {
            scenario: Some("history-sortkey-range".to_owned()),
            max_requests: Some(5),
            ..Default::default()
        }],
        default_budget: Some(DynamoScenarioBudget {
            max_requests: Some(5),
            max_evaluated_items: Some(500),
            ..Default::default()
        }),
        ..Default::default()
    })
    .expect("budget overrides succeed");
    assert_eq!(report.scenarios.len(), 4);
    assert!(!report.violations.is_empty());
}
