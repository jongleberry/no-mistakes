use super::{walk_executed, ExecutedWalk};
use crate::statements::facts::{extract_resolved_query_batch, ResolvedStatement};

fn assert_case(sql: &str, expected: ExecutedWalk) {
    let parsed = crate::parse::parse_postgres_sql(sql).unwrap();
    let mut walked = Vec::new();
    assert_eq!(walk_executed(&parsed[0], &mut walked), expected, "{sql}");
    assert_eq!(
        walked.len(),
        usize::from(expected == ExecutedWalk::Executed),
        "{sql}"
    );
    let batch = extract_resolved_query_batch(sql);
    assert!(!batch.parse_failed, "{sql}: {batch:?}");
    let facts = crate::statements::extract_sql_statement_facts(sql);
    match expected {
        ExecutedWalk::Executed => {
            assert_eq!(
                batch.statements,
                [ResolvedStatement::Projected { start: 0, end: 1 }],
                "{sql}"
            );
            assert!(!facts.parse_failed, "{sql}: {facts:?}");
            assert_eq!(facts.selects.len(), 1, "{sql}: {facts:?}");
        }
        ExecutedWalk::NotExecuted => {
            assert_eq!(batch.statements, [ResolvedStatement::NoRead], "{sql}");
            assert!(!facts.parse_failed, "{sql}: {facts:?}");
            assert!(facts.selects.is_empty(), "{sql}: {facts:?}");
        }
        ExecutedWalk::Unknown => {
            assert_eq!(
                batch.statements,
                [ResolvedStatement::UnprojectedReadable],
                "{sql}"
            );
            assert!(facts.parse_failed, "{sql}: {facts:?}");
            assert_eq!(facts.parse_failures.len(), 1, "{sql}: {facts:?}");
            assert!(facts.selects.is_empty(), "{sql}: {facts:?}");
        }
    }
}

#[test]
fn explain_analyse_and_analyze_match_with_and_without_parens_and_values() {
    for sql in [
        "EXPLAIN ANALYZE SELECT p.id FROM posts p",
        "EXPLAIN ANALYSE SELECT p.id FROM posts p",
        "explain analyse select p.id from posts p",
        "ExPlAiN AnAlYsE select p.id from posts p",
        "EXPLAIN ANALYSE VERBOSE SELECT p.id FROM posts p",
        "EXPLAIN (ANALYZE) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYSE) SELECT p.id FROM posts p",
        "EXPLAIN (analyse) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYZE true) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYZE TRUE) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYZE on) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYZE ON) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYZE 1) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYSE true) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYSE TRUE) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYSE on) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYSE ON) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYSE 1) SELECT p.id FROM posts p",
        "EXPLAIN (aNaLySe On) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYZE false, ANALYSE true) SELECT p.id FROM posts p",
        "EXPLAIN ANALYZE TABLE posts",
        "EXPLAIN ANALYSE TABLE posts",
    ] {
        assert_case(sql, ExecutedWalk::Executed);
    }
    for sql in [
        "EXPLAIN (ANALYZE false) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYZE FALSE) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYZE off) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYZE OFF) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYZE 0) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYSE false) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYSE FALSE) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYSE off) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYSE OFF) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYSE 0) SELECT p.id FROM posts p",
        "EXPLAIN (aNaLySe Off) SELECT p.id FROM posts p",
        "EXPLAIN (FORMAT JSON, ANALYSE false) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYSE true, ANALYZE false) SELECT p.id FROM posts p",
    ] {
        assert_case(sql, ExecutedWalk::NotExecuted);
    }
}

#[test]
fn explain_analyse_leaves_strings_comments_and_lines_intact() {
    let proj = |sql: &str| {
        let stmt = crate::parse::parse_postgres_sql(sql).unwrap();
        let sqlparser::ast::Statement::Query(q) = &stmt[0] else {
            panic!("query")
        };
        let sqlparser::ast::SetExpr::Select(s) = q.body.as_ref() else {
            panic!("select")
        };
        s.projection[0].to_string()
    };
    assert_eq!(
        proj("SELECT 'EXPLAIN ANALYSE SELECT id FROM posts' AS sample"),
        "'EXPLAIN ANALYSE SELECT id FROM posts' AS sample"
    );
    assert_eq!(
        proj("SELECT explain analyse FROM target"),
        "explain AS analyse"
    );
    let multiline = "-- EXPLAIN ANALYSE SELECT p.id FROM posts p;\nSELECT 'EXPLAIN ANALYSE';\nEXPLAIN\n/* EXPLAIN ANALYSE */\nANALYSE\nSELECT 'EXPLAIN ANALYSE', p.id\nFROM posts p";
    let batch = extract_resolved_query_batch(multiline);
    assert!(!batch.parse_failed, "{batch:?}");
    assert_eq!(batch.resolved_queries.len(), 2);
    assert_eq!(
        batch.resolved_queries[1].relations[0]
            .span
            .as_ref()
            .unwrap()
            .start
            .line,
        7
    );
    let facts = crate::statements::extract_sql_statement_facts(multiline);
    assert!(!facts.parse_failed, "{facts:?}");
    assert_eq!(facts.selects.len(), 1);
    assert_eq!(facts.selects[0].line, 7);
}

#[test]
fn unknown_explain_stays_distinct_from_non_executing_across_callers() {
    for sql in [
        "EXPLAIN (ANALYZE, RANGE_TABLE) SELECT p.id FROM posts p",
        "EXPLAIN (ANALYSE, RANGE_TABLE) SELECT p.id FROM posts p",
    ] {
        assert_case(sql, ExecutedWalk::Unknown);
    }
    let unknown_insert = crate::statements::extract_sql_statement_facts(
        "EXPLAIN (ANALYZE, RANGE_TABLE) INSERT INTO items (id) VALUES (1)",
    );
    assert!(unknown_insert.parse_failed);
    assert_eq!(unknown_insert.parse_failures[0].insert_keyword_count, 1);
    assert!(crate::offset::sql_has_offset_clause(
        "EXPLAIN (ANALYZE, RANGE_TABLE) SELECT id FROM posts OFFSET 10"
    )
    .is_err());
    assert!(!crate::offset::sql_has_offset_clause(
        "EXPLAIN (ANALYSE false) SELECT id FROM posts OFFSET 10"
    )
    .unwrap());
    let conflict_err = |sql: &str| {
        crate::statements::extract_sql_conflict_policy_facts(sql, &[])
            .variant_locations
            .unwrap()
            .conflict_error
    };
    assert!(conflict_err("EXPLAIN (ANALYZE, RANGE_TABLE) SELECT 1")
        .as_deref()
        .is_some_and(|e| e.contains("EXPLAIN options")));
    assert_eq!(conflict_err("EXPLAIN (ANALYSE false) SELECT 1"), None);
    let routine_unanalyzed = |sql: &str| {
        let prepared = crate::parse::PreparedSql::new(sql);
        let mut facts = crate::statements::extract_sql_statement_facts(sql);
        facts.project_routine_locks(sql, prepared.tokens());
        !facts.lock_inventory_unanalyzed.is_empty()
    };
    assert!(routine_unanalyzed(
        "CREATE FUNCTION f() RETURNS void LANGUAGE plpgsql AS $$ BEGIN SELECT 1; EXPLAIN (ANALYZE, RANGE_TABLE) SELECT id FROM jobs FOR UPDATE; END $$;"
    ));
    assert!(!routine_unanalyzed(
        "CREATE FUNCTION f() RETURNS void LANGUAGE plpgsql AS $$ BEGIN SELECT 1; EXPLAIN (ANALYSE false) SELECT id FROM jobs FOR UPDATE; END $$;"
    ));
    let trigger_unanalyzed = |body: &str| {
        let sql = format!(
            "CREATE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN SELECT 1; {body} END $$;"
        );
        !crate::migration::extract_migration_facts(&sql)
            .unanalyzable_statements
            .is_empty()
    };
    assert!(trigger_unanalyzed(
        "EXPLAIN (ANALYZE, RANGE_TABLE) SELECT id FROM jobs FOR UPDATE;"
    ));
    assert!(!trigger_unanalyzed(
        "EXPLAIN (ANALYSE false) SELECT id FROM jobs FOR UPDATE;"
    ));
    let multiline_trigger = concat!(
        "-- header\n",
        "CREATE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS $$\n",
        "BEGIN\n",
        "  SELECT 1;\n",
        "  EXPLAIN (ANALYZE, RANGE_TABLE) SELECT id FROM jobs FOR UPDATE;\n",
        "END\n",
        "$$;\n",
    );
    let trigger_facts = crate::migration::extract_migration_facts(multiline_trigger);
    let lines: Vec<_> = trigger_facts
        .unanalyzable_statements
        .iter()
        .map(|entry| entry.line)
        .collect();
    assert_eq!(lines, vec![5], "{trigger_facts:#?}");
}
