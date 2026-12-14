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
