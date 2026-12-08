use super::check_json_snapshot::assert_saved_fixture;
use std::path::PathBuf;

fn repo_rel(rel: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(rel),
    )
}

#[test]
fn postgres_inheritance_parent_siblings_issue_6225_snapshot() {
    let lock_ordering = repo_rel("test-cases/rules/postgres-lock-ordering/issue-6225/fixture");
    let cases = [
        (
            "grouping_not_aggregation",
            repo_rel("test-cases/rules/postgres-grouping-not-aggregation/issue-6225/fixture"),
            PathBuf::new(),
        ),
        ("lock_ordering", lock_ordering.clone(), PathBuf::new()),
        (
            "lock_ordering_ordering_coverage",
            lock_ordering.clone(),
            lock_ordering.join("ordering.yml"),
        ),
        (
            "conflict_ordering",
            repo_rel("test-cases/rules/postgres-conflict-ordering/issue-6225/fixture"),
            PathBuf::new(),
        ),
        (
            "lock_written_rows_only",
            repo_rel("test-cases/rules/postgres-lock-written-rows-only/issue-6225/fixture"),
            PathBuf::new(),
        ),
        (
            "json_relation_ids",
            repo_rel("test-cases/rules/postgres-json-relation-ids/issue-6225/fixture"),
            PathBuf::new(),
        ),
        (
            "materialized_view_shape",
            repo_rel("test-cases/rules/postgres-materialized-view-shape/issue-6225/fixture"),
            PathBuf::new(),
        ),
    ];
    assert_saved_fixture("postgres_inheritance_parent_siblings_issue_6225", &cases);
}
