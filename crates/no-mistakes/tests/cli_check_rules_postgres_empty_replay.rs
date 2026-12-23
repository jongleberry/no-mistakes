//! A replay that declares no table is reported once per rule, on the rule entry.
use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const CASES: [&str; 15] = [
    "unmatched",
    "no-create",
    "other-schema",
    "temporary-table",
    "typescript-only",
    "project",
    "created",
    "selected-table",
    "no-setting",
    "saved-catalog",
    "no-statement",
    "check-off",
    "project-limit",
    "option-include",
    "option-exclude",
];

fn assert_rule(rule: &str) {
    let root = rules_path(rule, "fixture", "replay-empty");
    let suppressed = rules_path(rule, "fixture", "replay-empty-suppressed");
    let mut cases: Vec<_> = CASES
        .iter()
        .map(|case| (*case, root.clone(), root.join(format!("{case}.yml"))))
        .collect();
    for case in ["with-options", "without-options"] {
        let config = suppressed.join(format!("{case}.yml"));
        cases.push((case, suppressed.clone(), config));
    }
    let name = format!("{}_empty_replay", rule.replace('-', "_"));
    assert_saved_fixture(&name, &cases);
}

#[test]
fn postgres_bounded_statements_empty_replay_check_json_snapshot() {
    assert_rule("postgres-bounded-statements");
}

#[test]
fn postgres_explicit_columns_empty_replay_check_json_snapshot() {
    assert_rule("postgres-explicit-columns");
}

#[test]
fn postgres_no_transformed_uuid_predicates_empty_replay_check_json_snapshot() {
    assert_rule("postgres-no-transformed-uuid-predicates");
}

#[test]
fn postgres_required_predicates_empty_replay_check_json_snapshot() {
    assert_rule("postgres-required-predicates");
}

#[test]
fn postgres_sql_shape_policy_empty_replay_check_json_snapshot() {
    assert_rule("postgres-sql-shape-policy");
}
