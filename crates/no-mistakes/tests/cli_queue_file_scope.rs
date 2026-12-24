//! `projects.<name>.queues.enqueues` / `workers` scope TypeScript queue files.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture() -> PathBuf {
    saved("file-scope")
}

fn saved(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop")
        .join(name)
        .join("fixture")
        .canonicalize()
        .unwrap()
}

fn run(root: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0"])
        .args(args)
        .args(["--format", "json", "--root"])
        .arg(root)
        .output()
        .unwrap();
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)))
}

/// One `kind file:line job` line per `queues check` finding.
fn findings(config: &str) -> Vec<String> {
    findings_in(&fixture(), config)
}

fn findings_in(root: &Path, config: &str) -> Vec<String> {
    let report = run(root, &["queues", "check", "--config", config]);
    report
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            format!(
                "{} {}:{} {}",
                finding["kind"].as_str().unwrap(),
                finding["file"].as_str().unwrap(),
                finding["line"],
                finding["job"].as_str().unwrap_or("-")
            )
        })
        .collect()
}

/// `queues edges` has no `--config`, so each case is selected as the default.
fn edges(config: &str) -> Vec<String> {
    let copy = crate::saved_fixture::materialize_path(&fixture());
    if config != ".no-mistakes.yml" {
        std::fs::copy(
            copy.path().join(config),
            copy.path().join(".no-mistakes.yml"),
        )
        .unwrap();
    }
    run(copy.path(), &["queues", "edges"])
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| {
            format!(
                "{} -> {}",
                edge["from"].as_str().unwrap(),
                edge["to"].as_str().unwrap()
            )
        })
        .collect()
}

const CONFIGS: [&str; 8] = [
    "unset.yml",
    "everything.yml",
    ".no-mistakes.yml",
    "enqueues-only.yml",
    "workers-only.yml",
    "enqueues-off.yml",
    "workers-off.yml",
    "both-off.yml",
];

fn report(of: fn(&str) -> Vec<String>) -> String {
    CONFIGS
        .iter()
        .map(|config| format!("## {config}\n{}\n", of(config).join("\n")))
        .collect()
}

#[test]
fn queue_file_scope_check_findings() {
    assert_eq!(findings("everything.yml"), findings("unset.yml"));
    insta::assert_snapshot!("queue_file_scope_findings", report(findings));
}

#[test]
fn queue_file_scope_edges() {
    assert_eq!(edges("everything.yml"), edges("unset.yml"));
    insta::assert_snapshot!("queue_file_scope_edges", report(edges));
}

#[test]
fn queue_file_scope_commands_agree() {
    let root = fixture();
    let config = root.join(".no-mistakes.yml");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_file_scope",
        &[("scoped", root.clone(), config)],
        &[],
        &[],
    );
    let aggregate: Vec<_> = reports["scoped"]["report"]["queues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| json!([finding["kind"], finding["file"], finding["line"]]))
        .collect();
    assert_eq!(
        aggregate,
        [
            json!(["unmatched-producer", "api/src/send.ts", 5]),
            json!(["unmatched-worker", "jobs/src/worker.ts", 4]),
        ]
    );
    assert_eq!(findings(".no-mistakes.yml").len(), aggregate.len());

    let plan = run(
        &root,
        &[
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            "jobs/src/processors.mts",
        ],
    );
    let selected: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].clone())
        .collect();
    assert_eq!(selected, [json!("api/src/send.test.ts")]);

    // The producer of `refund` is in scope and its worker is not: no edge.
    let dependents = run(&root, &["dependents", "jobs/tools/processors.mts"]);
    assert!(!dependents.to_string().contains("api/src/refund.ts"));
}

/// `self-dedup-enqueue` and `queue-cycle` judge a processor, so they follow
/// `workers` also when the processor's file is outside `enqueues`.
#[test]
fn queue_file_scope_processor_checks_follow_workers() {
    let root = saved("file-scope-processor");
    for config in [".no-mistakes.yml", "enqueues-off.yml"] {
        assert_eq!(
            findings_in(&root, config),
            [
                "queue-cycle workers/invoices.ts:4 -",
                "self-dedup-enqueue workers/orders.ts:7 ship",
            ],
            "{config}"
        );
    }
}
