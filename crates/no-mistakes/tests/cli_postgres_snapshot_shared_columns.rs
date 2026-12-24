//! Statements built from pushed filters, counted parameters and shared column lists.
use super::check_json_snapshot::{assert_saved_fixture_with_env_and_args, rules_path};

#[test]
fn postgres_issue_8755_check_json_snapshot() {
    let root = rules_path("postgres-lock-reason", "issue-8755", "fixture");
    assert_saved_fixture_with_env_and_args(
        "postgres_issue_8755",
        &[
            ("fixture", root.clone(), root.join("config.yml")),
            ("exclude", root.clone(), root.join("exclude.yml")),
            ("helpers", root.clone(), root.join("helpers.yml")),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn postgres_issue_8756_check_json_snapshot() {
    let root = rules_path("postgres-lock-reason", "issue-8756", "fixture");
    assert_saved_fixture_with_env_and_args(
        "postgres_issue_8756",
        &[
            ("fixture", root.clone(), root.join("config.yml")),
            ("project", root.clone(), root.join("project.yml")),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
}
