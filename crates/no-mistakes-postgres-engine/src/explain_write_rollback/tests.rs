use super::*;
use no_mistakes_postgres_sql::parse::PreparedSql;

fn project(name: &str) -> ExplainWriteRollbackFile {
    let path = crate::test_support::rule_fixture_root("postgres-explain-write-rollback")
        .join("projection")
        .join(name);
    let sql = std::fs::read_to_string(path).unwrap();
    let prepared = PreparedSql::new(&sql);
    let mut locations = Vec::new();
    let statements = prepared
        .parse_policy_with_locations(Some(&mut locations))
        .unwrap();
    collect(&statements, &locations)
}

#[test]
fn cte_wrapped_direct_writes_retain_outer_locations_and_transaction_outcomes() {
    let file = project("with-writes.sql");
    let plans: Vec<_> = file
        .writes
        .iter()
        .map(|plan| (plan.kind, plan.location.line, plan.autocommit))
        .collect();
    assert_eq!(
        plans,
        [
            ("INSERT", 4, true),
            ("UPDATE", 9, false),
            ("DELETE", 13, false),
            ("MERGE", 17, false),
            ("DELETE", 22, false),
        ],
    );
    assert!(file.unanalyzable.is_empty());
}

#[test]
fn unknown_savepoints_and_dynamic_read_only_settings_report_unanalyzable() {
    let file = project("unanalyzable-controls.sql");
    assert!(file.writes.is_empty());
    let lines: Vec<_> = file
        .unanalyzable
        .iter()
        .map(|item| item.location.line)
        .collect();
    assert_eq!(lines, [2, 3, 6, 7, 8, 9, 10, 11, 12, 13, 16, 17, 18]);
    assert!(format!("{file:?}").contains("UnanalyzablePlan"));
}

#[test]
fn quoted_savepoints_local_set_and_filtered_queries_keep_write_tracking_sound() {
    let file = project("coverage-cases.sql");
    let writes: Vec<_> = file
        .writes
        .iter()
        .map(|plan| (plan.kind, plan.location.line, plan.autocommit))
        .collect();
    assert_eq!(writes, [("UPDATE", 9, false), ("DELETE", 22, true)]);
    assert!(file.unanalyzable.is_empty());
    assert!(format!("{file:?}").contains("WritePlan"));
}
