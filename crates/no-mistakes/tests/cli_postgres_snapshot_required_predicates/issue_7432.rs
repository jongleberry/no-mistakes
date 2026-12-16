use super::super::check_json_snapshot::assert_saved_fixture;
use super::{rules_path, RULE};

#[test]
fn postgres_required_predicates_issue_7432_delete_using_unnest_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "issue-7432-delete-using-unnest");
    assert_saved_fixture(
        "postgres_required_predicates_issue_7432_delete_using_unnest",
        &[("delete_using", root.clone(), root.join(".no-mistakes.yml"))],
    );
}
