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
