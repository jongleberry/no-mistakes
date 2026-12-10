use super::{rules_path, RULE};
use super::super::check_json_snapshot::assert_saved_fixture_report;

#[test]
fn postgres_required_predicates_partition_review_check_json_snapshot() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/schema-supplement/foreign-partition");
    let reports = assert_saved_fixture_report(
        "postgres_required_predicates_partition_review",
        &[("replay", root.clone(), root.join("final-review.yml"))],
        &[],
        &[],
    );
    let mut targets: Vec<_> = reports["replay"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| rule["target"].as_str().unwrap())
        .collect();
    targets.sort_unstable();
    assert_eq!(targets, ["handled", "maybe_moved", "moved", "renamed", "replaced", "unrelated"]);
}

#[test]
fn postgres_required_predicates_suppression_audit_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "default-only-partition");
    let cases = ["suppression-audit-before", "suppression-audit"]
        .map(|mode| (mode, root.clone(), root.join(format!("{mode}.yml"))));
    assert_saved_fixture_report(
        "postgres_required_predicates_suppression_audit",
        &cases,
        &[],
        &[],
    );
}
