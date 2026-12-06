use no_mistakes::queue::analyze_project;
use std::path::Path;
use std::process::Command;

#[test]
fn prepared_queue_dispatch_preserves_findings_across_rule_families() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let required_root = repo_root.join("fixtures/check/queue-required-config/default-on");

    let required = analyze_project(&required_root, None, &[]).unwrap();
    assert!(
        required
            .check
            .iter()
            .any(|f| f.kind == "missing-job-option" && f.message == "job options missing attempts"),
        "{:?}",
        required.check
    );

    let cli_output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--jobs", "1", "--root"])
        .arg(&required_root)
        .output()
        .expect("run no-mistakes check");
    assert_eq!(cli_output.status.code(), Some(1));
    let cli_report: serde_json::Value = serde_json::from_slice(&cli_output.stdout).unwrap();
    assert_eq!(
        cli_report["queues"],
        serde_json::json!([{
            "file": "enqueue.ts",
            "job": "render",
            "kind": "missing-job-option",
            "line": 4,
            "message": "job options missing attempts",
            "queueFile": "enqueue.ts",
            "queueName": "dispatch"
        }])
    );

    let debounce = analyze_project(
        &repo_root.join("test-cases/queue-ast-hop/debounce-ttl/fixture"),
        None,
        &[],
    )
    .unwrap();
    assert!(
        debounce.check.iter().any(|f| f.kind == "debounce-ttl"),
        "{:?}",
        debounce.check
    );

    let priority = analyze_project(
        &repo_root.join("test-cases/queue-ast-hop/priority-mix/fixture"),
        None,
        &[],
    )
    .unwrap();
    assert!(
        priority
            .check
            .iter()
            .any(|f| f.kind == "mixed-priority" && f.queue_name.as_deref() == Some("widgets")),
        "{:?}",
        priority.check
    );
}

#[test]
fn queue_rules_edits_route_to_crate_and_contract_without_workspace_fallback() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cargo_checks = |file: &str| {
        let args = no_mistakes::impacted_checks::ImpactedChecksArgs {
            files: vec![file.into()],
            root: repo_root.clone(),
            config: None,
            tsconfig: None,
            base: None,
            head: None,
            changed_file: Vec::new(),
            changed_files: None,
            diff: None,
            diff_stdin: false,
            diff_command: None,
            diff_content: None,
            format: None,
            json: false,
            environment: "pre-push".to_string(),
            generic_only: true,
            skip_always: false,
            timings: false,
            diagnose_empty: false,
        };
        let report = no_mistakes::impacted_checks::generate_impacted_checks(&args).unwrap();
        assert!(!report.fallback_triggered, "{file}");
        let mut names: Vec<String> = report
            .checks
            .into_iter()
            .filter(|check| check.command.first().map(String::as_str) == Some("cargo"))
            .map(|check| check.name)
            .collect();
        names.sort();
        names
    };
    for file in [
        "crates/no-mistakes-rules-queues/src/priority_mix.rs",
        "crates/no-mistakes-rules-queues/src/job_options.rs",
        "test-cases/queue-ast-hop/priority-mix/fixture/mixed.ts",
    ] {
        assert_eq!(
            cargo_checks(file),
            vec!["rust-queues-rules-contract", "rust-queues-rules-validation"],
            "{file}"
        );
    }
    for file in [
        "test-cases/queue-ast-hop/job-options/fixture/queues.ts",
        "test-cases/queue-ast-hop/job-option-memo/fixture/objects.ts",
        "test-cases/queue-ast-hop/scheduler-binding-pass/fixture/forward.ts",
    ] {
        assert_eq!(
            cargo_checks(file),
            vec!["rust-queues-rules-validation"],
            "{file}"
        );
    }
    assert_eq!(
        cargo_checks("crates/no-mistakes/tests/queue_rules_contract.rs"),
        vec!["rust-queues-rules-contract"]
    );
}
