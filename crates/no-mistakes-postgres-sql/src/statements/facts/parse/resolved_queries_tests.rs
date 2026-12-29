use super::extract_sql_statement_facts_with_policy;
use crate::statement_facts::SqlLocationDemand;
use crate::statements::{SqlStatementFileFacts, StatementPolicySources};

fn facts(sql: &str) -> SqlStatementFileFacts {
    extract_sql_statement_facts_with_policy(
        sql,
        false,
        None,
        SqlLocationDemand::None,
        StatementPolicySources {
            collect_resolved_queries: true,
            ..Default::default()
        },
        false,
    )
}

#[test]
fn queries_contained_by_ddl_copy_and_cursors_are_resolved() {
    let cases = [
        "CREATE TABLE copied AS SELECT r.id FROM records r;",
        "CREATE VIEW visible AS SELECT r.id FROM records r;",
        "CREATE MATERIALIZED VIEW materialized AS SELECT r.id FROM records r;",
        "COPY (SELECT r.id FROM records r) TO STDOUT;",
        "DECLARE read_cursor CURSOR FOR SELECT r.id FROM records r;",
    ];
    for sql in cases {
        let facts = facts(sql);
        assert_eq!(facts.resolved_queries.len(), 1, "{sql}");
        let query = &facts.resolved_queries[0];
        assert!(query.complete, "{sql}: {query:?}");
        assert!(
            query.relations.iter().any(|relation| {
                relation
                    .name
                    .as_ref()
                    .is_some_and(|name| name.sql == "records")
            }),
            "{sql}: {query:?}"
        );
    }
}

#[test]
fn statements_without_contained_queries_do_not_resolve() {
    for sql in [
        "CREATE TABLE copied (id integer);",
        "COPY records FROM STDIN;",
        "CREATE INDEX copied_id ON copied (id);",
    ] {
        assert!(facts(sql).resolved_queries.is_empty(), "{sql}");
    }
}

#[test]
fn unsupported_contained_query_stays_incomplete() {
    for sql in [
        "CREATE TABLE copied AS TABLE records;",
        "DECLARE unsupported_cursor CURSOR FOR TABLE records;",
    ] {
        let facts = facts(sql);
        assert_eq!(facts.resolved_queries.len(), 1, "{sql}");
        let query = &facts.resolved_queries[0];
        assert!(!query.complete, "{sql}: {query:?}");
        assert!(!query.unsupported.is_empty(), "{sql}: {query:?}");
    }
}

#[test]
fn unsupported_contained_queries_in_one_file_each_stay_incomplete() {
    let facts = facts(
        "CREATE TABLE copied AS TABLE records;\
         DECLARE unsupported_cursor CURSOR FOR TABLE records;",
    );
    assert_eq!(facts.resolved_queries.len(), 2);
    assert!(facts.resolved_queries.iter().all(|query| !query.complete));
    assert!(facts
        .resolved_queries
        .iter()
        .all(|query| !query.unsupported.is_empty()));
}

#[test]
fn contained_query_without_relation_reads_stays_complete() {
    let facts = facts("CREATE TABLE copied AS VALUES (1);");
    assert_eq!(facts.resolved_queries.len(), 1);
    assert!(facts.resolved_queries[0].complete);
    assert!(facts.resolved_queries[0].relations.is_empty());
}
