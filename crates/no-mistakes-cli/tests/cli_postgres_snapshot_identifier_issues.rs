//! One module for each issue of `postgres-no-unbounded-sql-identifier`.
use super::check_json_snapshot;

#[path = "cli_postgres_snapshot_identifier_vitest_each.rs"]
mod vitest_each;

#[path = "cli_postgres_snapshot_identifier_issue_3501.rs"]
mod issue_3501;

#[path = "cli_postgres_snapshot_identifier_issue_8771.rs"]
mod issue_8771;

#[path = "cli_postgres_snapshot_identifier_issue_8839.rs"]
mod issue_8839;

#[path = "cli_postgres_snapshot_identifier_issue_8849.rs"]
mod issue_8849;

#[path = "cli_postgres_snapshot_identifier_issue_9166.rs"]
mod issue_9166;

#[path = "cli_postgres_snapshot_identifier_issue_9248.rs"]
mod issue_9248;

#[path = "cli_postgres_snapshot_identifier_issue_9866.rs"]
mod issue_9866;

#[test]
fn postgres_identifier_issue_9852_check_json_snapshot() {
    let root = check_json_snapshot::rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "issue-9852",
    );
    let report = check_json_snapshot::assert_saved_fixture_report(
        "postgres_identifier_issue_9852",
        &[("max", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["max"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["target"], "schema");
}
