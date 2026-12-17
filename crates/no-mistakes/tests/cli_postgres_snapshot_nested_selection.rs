use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_no_test_state_mutation_nested_selection_check_json_snapshot() {
    let rule = "postgres-no-test-state-mutation";
    let config = rules_path(rule, "nested-selection", "config.yml");
    let mut root = config.clone();
    root.pop();
    assert_saved_fixture_report(
        "postgres_no_test_state_mutation_nested_selection",
        &[("nested_selection", root, config)],
        &[],
        &[
            "--only",
            "postgres-no-test-state-mutation",
            "--include-sql-verdicts",
        ],
    );
}
