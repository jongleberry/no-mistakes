//! Issue #6278 (bottom of file): a low-effort identifier rule must not stop a
//! default-effort embedded-SQL rule from reading files outside the low rule's scan.
use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report, rules_path};
use serde_json::Value;

#[test]
fn low_copy_pass_through_check_json_snapshot() {
    shape(
        "low-copy-pass-through",
        "postgres_annotation_low_copy_pass_through",
    );
}

#[test]
fn low_conditional_callee_check_json_snapshot() {
    shape(
        "low-conditional-callee",
        "postgres_annotation_low_conditional_callee",
    );
}

fn shape(fixture: &str, snapshot: &str) {
    let root = rules_path("postgres-require-query-annotation", "fixture", fixture);
    assert_saved_fixture(snapshot, &[(fixture, root, Default::default())]);
}

const LOW: &str = "postgres-no-unbounded-sql-identifier";

fn run(snapshot: &str, only: &[&str]) -> Value {
    let root = rules_path(
        "postgres-lock-ordering",
        "fixture",
        "low-effort-test-require-pair",
    );
    let args: Vec<&str> = only.iter().flat_map(|rule| ["--only", *rule]).collect();
    let report = assert_saved_fixture_report(
        snapshot,
        &[("fixture", root, Default::default())],
        &[],
        &args,
    );
    report["fixture"]["report"].clone()
}

fn findings_for(report: &Value, rule: &str) -> Vec<Value> {
    report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["rule"] == rule)
        .cloned()
        .collect()
}

fn assert_pair_matches_solo(rule: &str, pair: &str, solo: &str, low_solo: &str) {
    let together = run(pair, &[rule, LOW]);
    assert!(
        together.get("incomplete").is_none() && together.get("error").is_none(),
        "{rule} with {LOW} must complete: {together}"
    );
    let alone = run(solo, &[rule]);
    let low_alone = run(low_solo, &[LOW]);
    assert_eq!(findings_for(&together, rule), findings_for(&alone, rule));
    assert_eq!(findings_for(&together, LOW), findings_for(&low_alone, LOW));
}

#[test]
fn lock_ordering_with_low_identifier_rule_check_json_snapshot() {
    assert_pair_matches_solo(
        "postgres-lock-ordering",
        "postgres_low_pair_lock_ordering",
        "postgres_low_pair_lock_ordering_alone",
        "postgres_low_pair_identifier_alone",
    );
}

#[test]
fn json_relation_ids_with_low_identifier_rule_check_json_snapshot() {
    assert_pair_matches_solo(
        "postgres-json-relation-ids",
        "postgres_low_pair_json_relation_ids",
        "postgres_low_pair_json_relation_ids_alone",
        "postgres_low_pair_identifier_alone",
    );
}
