use crate::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report};
use serde_json::Value;
use std::path::PathBuf;

fn file_findings(report: &Value, key: &str, file: &str) -> Vec<(String, String)> {
    let mut out = report[key]["report"]["rules"]
        .as_array()
        .expect("rules array")
        .iter()
        .filter(|entry| entry["file"].as_str() == Some(file))
        .map(|entry| {
            (
                entry["rule"].as_str().unwrap_or_default().to_owned(),
                entry["message"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect::<Vec<_>>();
    out.sort();
    out
}

#[test]
fn python_walker_followups_check_json_snapshot() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture");
    let followups = base.join("python-walker-followups");
    let demo = base.join("python-walker-demo");
    assert_saved_fixture(
        "python_walker_followups",
        &[
            (
                "python-walker-followups",
                followups.clone(),
                followups.join(".no-mistakes.yml"),
            ),
            (
                "python-walker-demo",
                demo.clone(),
                demo.join(".no-mistakes.yml"),
            ),
        ],
    );
}

#[test]
fn python_module_scope_parity_check_json_snapshot() {
    let parity = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/python-module-scope-parity");
    let report = assert_saved_fixture_report(
        "python_module_scope_parity",
        &[(
            "python-module-scope-parity",
            parity.clone(),
            parity.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    let d_top = file_findings(
        &report,
        "python-module-scope-parity",
        "dynamo_module_top.py",
    );
    let d_via_fn = file_findings(
        &report,
        "python-module-scope-parity",
        "dynamo_module_via_fn.py",
    );
    let d_fn = file_findings(&report, "python-module-scope-parity", "dynamo_function.py");
    assert!(!d_top.is_empty(), "expected DynamoDB findings");
    assert_eq!(d_top, d_via_fn, "module top vs module via fn parity");
    assert_eq!(d_top, d_fn, "module vs function parity for DynamoDB");

    let c_top = file_findings(
        &report,
        "python-module-scope-parity",
        "celery_module_top.py",
    );
    let c_via_fn = file_findings(
        &report,
        "python-module-scope-parity",
        "celery_module_via_fn.py",
    );
    let c_fn = file_findings(&report, "python-module-scope-parity", "celery_function.py");
    assert!(!c_top.is_empty(), "expected Celery findings");
    assert_eq!(c_top, c_via_fn, "module top vs module via fn parity");
    assert_eq!(c_top, c_fn, "module vs function parity for Celery");

    for clean in [
        "dynamo_clean_module.py",
        "dynamo_clean_function.py",
        "celery_clean_module.py",
        "celery_clean_function.py",
    ] {
        let got = file_findings(&report, "python-module-scope-parity", clean);
        assert!(got.is_empty(), "expected no findings for {clean}: {got:?}");
    }
}

#[test]
fn python_uncertain_bindings_check_json_snapshot() {
    let uncertain = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/python-uncertain-bindings");
    let report = assert_saved_fixture_report(
        "python_uncertain_bindings",
        &[(
            "python-uncertain-bindings",
            uncertain.clone(),
            uncertain.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    for reported in ["dynamo_reported.py", "celery_reported.py"] {
        assert!(
            !file_findings(&report, "python-uncertain-bindings", reported).is_empty(),
            "expected findings for {reported}"
        );
    }
    for clean in ["dynamo_clean.py", "celery_clean.py"] {
        let got = file_findings(&report, "python-uncertain-bindings", clean);
        assert!(got.is_empty(), "expected no findings for {clean}: {got:?}");
    }
}

#[test]
fn python_control_flow_exits_check_json_snapshot() {
    let exits = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/python-control-flow-exits");
    let report = assert_saved_fixture_report(
        "python_control_flow_exits",
        &[(
            "python-control-flow-exits",
            exits.clone(),
            exits.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    for reported in ["dynamo_reported.py", "celery_reported.py"] {
        assert!(
            !file_findings(&report, "python-control-flow-exits", reported).is_empty(),
            "expected findings for {reported}"
        );
    }
    for clean in ["dynamo_clean.py", "celery_clean.py"] {
        let got = file_findings(&report, "python-control-flow-exits", clean);
        assert!(got.is_empty(), "expected no findings for {clean}: {got:?}");
    }
}

#[test]
fn python_exiting_branches_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/python-exiting-branches");
    assert_saved_fixture(
        "python_exiting_branches",
        &[(
            "python-exiting-branches",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
    );
}

#[test]
fn celery_tasks_check_json_snapshot() {
    let root = crate::check_json_snapshot::rules_path(
        "queue-no-enqueue-in-transaction",
        "fixture",
        "celery-tasks",
    );
    let config = root.join(".no-mistakes.yml");
    let review = root.with_file_name("celery-review");
    let config_review = review.join(".no-mistakes.yml");
    let reports = assert_saved_fixture_report(
        "celery_tasks",
        &[("tasks", root, config), ("review", review, config_review)],
        &[],
        &[],
    );
    let review = &reports["review"]["report"];
    assert_eq!(review["rules"].as_array().unwrap().len(), 45);
    assert_eq!(review["advisories"].as_array().unwrap().len(), 56);
    let report = &reports["tasks"]["report"];
    assert_eq!(report["rules"].as_array().unwrap().len(), 9);
    assert_eq!(report["advisories"].as_array().unwrap().len(), 2);
}

#[test]
fn celery_iterator_reads_and_helper_limit_check_json_snapshot() {
    let root = crate::check_json_snapshot::rules_path(
        "queue-no-enqueue-in-transaction",
        "fixture",
        "celery-iterators",
    );
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture("celery_iterators", &[("iterators", root, config)]);
}

#[test]
fn python_cursor_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/python-cursor");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture("python_cursor", &[("python-cursor", root, config)]);
}
