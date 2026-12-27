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
