use super::recover_do_body;

#[test]
fn guarded_schema_action_only_leaves_the_cursor_read_unanalyzable() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-required-predicates/fixture/do-guarded-certification/sql/001.sql"
    ));
    let facts = crate::extract_sql_statement_facts(sql);
    let lines: Vec<_> = facts
        .parse_failures
        .iter()
        .map(|failure| failure.line)
        .collect();
    assert_eq!(lines, [8], "{facts:#?}");
}

#[test]
fn assignments_recover_after_keyword_targets_and_incomplete_wrappers() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/do-assignment-after-wrapper.sql"
    ));
    for (line, (incomplete, call_count)) in sql.lines().zip([(false, 1), (true, 2)]) {
        let body = line
            .strip_prefix("DO $$ ")
            .and_then(|body| body.strip_suffix(" $$;"))
            .expect("fixture uses a dollar-quoted DO body");
        let (_, (_, relation_free)) = recover_do_body(body);
        assert_eq!(relation_free, !incomplete, "{line}");

        let facts = crate::extract_sql_statement_facts(line);
        assert_eq!(
            facts
                .function_calls
                .iter()
                .filter(|call| call.name_parts == ["abs"])
                .count(),
            call_count,
            "{line}: {facts:#?}",
        );
        assert_eq!(facts.parse_failed, incomplete, "{line}: {facts:#?}");
    }
}

#[test]
fn a_lock_that_opens_a_branch_is_recorded_instead_of_reported() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/source/regress-utilities/do-conditional-lock.sql");
    let sql = std::fs::read_to_string(path).unwrap();
    assert_eq!(sql.lines().count(), 2, "{sql}");
    for line in sql.lines() {
        let facts = crate::statements::extract_sql_statement_facts(line);
        assert!(facts.parse_failures.is_empty(), "{line}");
        let locked = vec![Some("jobs".to_string())];
        assert_eq!(facts.lock_writes.table_locks, locked, "{line}");
    }
}
