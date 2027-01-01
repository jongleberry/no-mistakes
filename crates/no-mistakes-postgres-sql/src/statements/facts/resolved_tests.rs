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

    let explain_analyze = extract_resolved_query_batch("EXPLAIN ANALYZE SELECT id FROM posts");
    assert!(!explain_analyze.parse_failed, "{explain_analyze:?}");
    assert_eq!(
        explain_analyze.statements,
        [ResolvedStatement::Projected { start: 0, end: 1 }]
    );
    assert_eq!(explain_analyze.resolved_queries.len(), 1);

    let explain_analyse = extract_resolved_query_batch("EXPLAIN (ANALYSE) SELECT id FROM posts");
    assert!(!explain_analyse.parse_failed, "{explain_analyse:?}");
    assert_eq!(
        explain_analyse.statements,
        [ResolvedStatement::Projected { start: 0, end: 1 }]
    );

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
