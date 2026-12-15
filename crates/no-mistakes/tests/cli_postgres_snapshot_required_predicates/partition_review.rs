use super::super::check_json_snapshot::assert_saved_fixture_report;
use super::{rules_path, RULE};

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
    assert_eq!(
        targets,
        [
            "escape_moved",
            "handled",
            "maybe_moved",
            "moved",
            "renamed",
            "replaced",
            "unrelated"
        ]
    );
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

#[test]
fn postgres_required_predicates_rollback_name_reuse_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "rollback-name-reuse");
    let cases =
        ["replay", "catalog"].map(|mode| (mode, root.clone(), root.join(format!("{mode}.yml"))));
    let reports = assert_saved_fixture_report(
        "postgres_required_predicates_rollback_name_reuse",
        &cases,
        &[],
        &[],
    );
    for mode in ["replay", "catalog"] {
        let rules = reports[mode]["report"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 1, "{mode}");
        assert_eq!(rules[0]["target"], "events", "{mode}");
    }
}

#[test]
fn postgres_required_predicates_reachable_rollback_check_json_snapshot() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/schema-supplement/foreign-partition");
    let reports = assert_saved_fixture_report(
        "postgres_required_predicates_reachable_rollback",
        &[("replay", root.clone(), root.join("reachable-rollback.yml"))],
        &[],
        &[],
    );
    let rules = reports["replay"]["report"]["rules"].as_array().unwrap();
    let mut targets: Vec<_> = rules
        .iter()
        .map(|rule| rule["target"].as_str().unwrap())
        .collect();
    targets.sort_unstable();
    assert_eq!(targets, ["commit_events", "loop_events"]);
}

#[test]
fn postgres_required_predicates_transaction_boundaries_check_json_snapshot() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/schema-state/edge-cases");
    assert_saved_fixture_report(
        "postgres_required_predicates_transaction_boundaries",
        &[(
            "replay",
            root.clone(),
            root.join("transaction-predicates.yml"),
        )],
        &[],
        &[],
    );
}

#[test]
fn postgres_required_predicates_unknown_rename_check_json_snapshot() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/schema-state/edge-cases");
    assert_saved_fixture_report(
        "postgres_required_predicates_unknown_rename",
        &[("replay", root.clone(), root.join("rename-layout.yml"))],
        &[],
        &[],
    );
}
