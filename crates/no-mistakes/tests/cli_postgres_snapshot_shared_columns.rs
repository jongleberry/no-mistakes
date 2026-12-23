//! Statements built from pushed filters, counted parameters and shared column lists.
use super::check_json_snapshot;

/// `scope` is the config that limits the files the rule reads.
fn snapshot(name: &str, issue: &str, scope: &str) {
    let root = check_json_snapshot::rules_path("postgres-lock-reason", issue, "fixture");
    check_json_snapshot::assert_saved_fixture_with_env_and_args(
        name,
        &[
            ("fixture", root.clone(), root.join("config.yml")),
            (scope, root.clone(), root.join(format!("{scope}.yml"))),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn postgres_issue_8755_check_json_snapshot() {
    snapshot("postgres_issue_8755", "issue-8755", "exclude");
}

#[test]
fn postgres_issue_8756_check_json_snapshot() {
    snapshot("postgres_issue_8756", "issue-8756", "project");
}
