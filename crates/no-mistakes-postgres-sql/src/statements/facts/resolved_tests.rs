use super::*;

#[test]
fn classifies_individual_statements_without_whole_input_heuristics() {
    let empty = extract_resolved_query_batch("-- comment only\n  ; ");
    assert!(!empty.parse_failed);
    assert!(empty.statements.is_empty());
    assert!(empty.resolved_queries.is_empty());

    for sql in [
        "SET LOCAL statement_timeout = 0",
        "SET CONSTRAINTS ALL DEFERRED",
        "RESET ALL",
        "SHOW search_path",
        "BEGIN",
        "COMMIT",
        "ROLLBACK",
        "SAVEPOINT s1",
        "RELEASE SAVEPOINT s1",
        "DISCARD ALL",
        "DEALLOCATE ALL",
        "CLOSE c",
        "LISTEN ch",
        "UNLISTEN ch",
        "NOTIFY ch",
        "LOCK TABLE posts IN SHARE MODE",
        "TRUNCATE posts",
        "COMMENT ON TABLE posts IS 'x'",
        "GRANT SELECT ON posts TO app",
        "REVOKE SELECT ON posts FROM app",
        "VACUUM posts",
        "ANALYZE posts",
        "COPY posts FROM STDIN",
        "CREATE TABLE plain (id int)",
        "CREATE INDEX idx_posts_id ON posts (id)",
        "CREATE SCHEMA s",
        "ALTER TABLE posts ADD COLUMN extra int",
        "DROP TABLE posts",
        "EXPLAIN SELECT p.id FROM posts p",
        "EXPLAIN EXECUTE p",
    ] {
        let batch = extract_resolved_query_batch(sql);
        assert!(!batch.parse_failed, "{sql}: {batch:?}");
        assert!(
            !batch.statements.is_empty()
                && batch
                    .statements
                    .iter()
                    .all(|s| *s == ResolvedStatement::NoRead),
            "{sql}: {batch:?}"
        );
        assert!(batch.resolved_queries.is_empty(), "{sql}: {batch:?}");
    }
}

#[test]
fn marks_unprojected_readable_statements_and_explain_forms() {
    for sql in [
        "COPY posts TO STDOUT",
        "EXECUTE read_posts",
        "CALL read_posts()",
        "FETCH NEXT FROM c",
        "REFRESH MATERIALIZED VIEW mv",
        "EXPLAIN EXECUTE read_posts(1)",
        "EXPLAIN (UNKNOWN_OPT) SELECT p.id FROM posts p",
        "EXPLAIN ANALYZE EXECUTE read_posts",
        "DO $$ BEGIN NULL; END $$",
    ] {
        let batch = extract_resolved_query_batch(sql);
        assert!(!batch.parse_failed, "{sql}: {batch:?}");
        assert!(
            batch
                .statements
                .contains(&ResolvedStatement::UnprojectedReadable),
            "{sql}: {batch:?}"
        );
    }

    let do_read = extract_resolved_query_batch("DO $$ BEGIN PERFORM id FROM posts; END $$");
    assert!(do_read.parse_failed, "{do_read:?}");

    for sql in [
        "EXPLAIN ANALYZE SELECT id FROM posts",
        "EXPLAIN (ANALYSE) SELECT id FROM posts",
    ] {
        let explained = extract_resolved_query_batch(sql);
        assert!(!explained.parse_failed, "{sql}: {explained:?}");
        assert_eq!(
            explained.statements,
            [ResolvedStatement::Projected { start: 0, end: 1 }],
            "{sql}: {explained:?}"
        );
        assert_eq!(explained.resolved_queries.len(), 1, "{sql}: {explained:?}");
    }

    let prepared = extract_resolved_query_batch("PREPARE q AS SELECT id FROM posts");
    assert!(!prepared.parse_failed, "{prepared:?}");
    assert_eq!(
        prepared.statements,
        [ResolvedStatement::Projected { start: 0, end: 1 }]
    );

    let ctas = extract_resolved_query_batch("CREATE TABLE copied AS SELECT id FROM posts");
    assert!(!ctas.parse_failed, "{ctas:?}");
    assert_eq!(
        ctas.statements,
        [ResolvedStatement::Projected { start: 0, end: 1 }]
    );

    let mixed = extract_resolved_query_batch("SELECT 1; COPY posts TO STDOUT");
    assert!(!mixed.parse_failed, "{mixed:?}");
    assert_eq!(
        mixed.statements,
        [
            ResolvedStatement::Projected { start: 0, end: 1 },
            ResolvedStatement::UnprojectedReadable,
        ]
    );
    assert_eq!(mixed.resolved_queries.len(), 1);

    let bad_parse = extract_resolved_query_batch("SELECT FROM (");
    assert!(bad_parse.parse_failed, "{bad_parse:?}");

    let mixed_bad = extract_resolved_query_batch("SELECT id FROM posts; SELECT FROM (");
    assert!(mixed_bad.parse_failed, "{mixed_bad:?}");
    assert!(
        mixed_bad
            .statements
            .contains(&ResolvedStatement::Projected { start: 0, end: 1 }),
        "{mixed_bad:?}"
    );
    assert_eq!(mixed_bad.resolved_queries.len(), 1);

    let mixed_do = extract_resolved_query_batch("SELECT id FROM posts; DO $$ BEGIN NULL; END $$");
    assert!(!mixed_do.parse_failed, "{mixed_do:?}");
    assert!(
        mixed_do
            .statements
            .contains(&ResolvedStatement::Projected { start: 0, end: 1 }),
        "{mixed_do:?}"
    );
    assert!(
        mixed_do
            .statements
            .contains(&ResolvedStatement::UnprojectedReadable),
        "{mixed_do:?}"
    );
    assert_eq!(mixed_do.resolved_queries.len(), 1);
}

#[test]
fn explain_analyse_and_analyze_match_with_and_without_parens_and_values() {
    let executing = [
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
    ];
    for sql in executing {
        let batch = extract_resolved_query_batch(sql);
        assert!(!batch.parse_failed, "{sql}: {batch:?}");
        assert_eq!(
            batch.statements,
            [ResolvedStatement::Projected { start: 0, end: 1 }],
            "{sql}: {batch:?}"
        );
        assert_eq!(batch.resolved_queries.len(), 1, "{sql}: {batch:?}");

        let facts = crate::statements::extract_sql_statement_facts(sql);
        assert!(!facts.parse_failed, "{sql}: {facts:?}");
        assert_eq!(facts.selects.len(), 1, "{sql}: {facts:?}");
    }

    let non_executing = [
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
    ];
    for sql in non_executing {
        let batch = extract_resolved_query_batch(sql);
        assert!(!batch.parse_failed, "{sql}: {batch:?}");
        assert_eq!(
            batch.statements,
            [ResolvedStatement::NoRead],
            "{sql}: {batch:?}"
        );
        assert!(batch.resolved_queries.is_empty(), "{sql}: {batch:?}");

        let facts = crate::statements::extract_sql_statement_facts(sql);
        assert!(!facts.parse_failed, "{sql}: {facts:?}");
        assert!(facts.selects.is_empty(), "{sql}: {facts:?}");
    }

    // Standalone TABLE form also normalizes before table rewriting.
    for sql in ["EXPLAIN ANALYZE TABLE posts", "EXPLAIN ANALYSE TABLE posts"] {
        let batch = extract_resolved_query_batch(sql);
        assert!(!batch.parse_failed, "{sql}: {batch:?}");
        assert_eq!(
            batch.statements,
            [ResolvedStatement::Projected { start: 0, end: 1 }],
            "{sql}: {batch:?}"
        );
        let facts = crate::statements::extract_sql_statement_facts(sql);
        assert!(!facts.parse_failed, "{sql}: {facts:?}");
        assert_eq!(facts.selects.len(), 1, "{sql}: {facts:?}");
    }
}

#[test]
fn explain_analyse_leaves_strings_comments_and_lines_intact() {
    let literal =
        crate::parse::parse_postgres_sql("SELECT 'EXPLAIN ANALYSE SELECT id FROM posts' AS sample")
            .unwrap();
    let sqlparser::ast::Statement::Query(query) = &literal[0] else {
        panic!("expected query");
    };
    let sqlparser::ast::SetExpr::Select(select) = query.body.as_ref() else {
        panic!("expected select");
    };
    assert_eq!(
        select.projection[0].to_string(),
        "'EXPLAIN ANALYSE SELECT id FROM posts' AS sample"
    );

    let alias = crate::parse::parse_postgres_sql("SELECT explain analyse FROM target").unwrap();
    let sqlparser::ast::Statement::Query(query) = &alias[0] else {
        panic!("expected query");
    };
    let sqlparser::ast::SetExpr::Select(select) = query.body.as_ref() else {
        panic!("expected select");
    };
    assert_eq!(select.projection[0].to_string(), "explain AS analyse");

    let multiline = "-- EXPLAIN ANALYSE SELECT p.id FROM posts p;\nSELECT 'EXPLAIN ANALYSE';\nEXPLAIN\n/* EXPLAIN ANALYSE */\nANALYSE\nSELECT 'EXPLAIN ANALYSE', p.id\nFROM posts p";
    let batch = extract_resolved_query_batch(multiline);
    assert!(!batch.parse_failed, "{batch:?}");
    assert_eq!(batch.resolved_queries.len(), 2, "{batch:?}");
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
    assert_eq!(facts.selects.len(), 1, "{facts:?}");
    assert_eq!(facts.selects[0].line, 7);
}
