use super::*;
use crate::source::ResolvedQueries;
use crate::statement_facts::SqlLocationDemand;
use crate::statements::{SqlStatementFileFacts, StatementPolicySources};
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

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

#[test]
fn cursor_without_a_projectable_query_is_incomplete() {
    let sql = "DECLARE incomplete_cursor CURSOR FOR SELECT 1;";
    for clear_names in [false, true] {
        let mut statement = Parser::parse_sql(&PostgreSqlDialect {}, sql)
            .unwrap()
            .remove(0);
        let Statement::Declare { stmts, .. } = &mut statement else {
            panic!("fixture parses as DECLARE");
        };
        stmts[0].for_query = None;
        if clear_names {
            stmts[0].names.clear();
        }
        let mut resolved = ResolvedQueries::new(sql, true);
        resolved.collect(&statement, &[], None, true);
        assert_eq!(resolved.facts.len(), 1);
        let query = &resolved.facts[0];
        assert!(!query.complete, "clear_names={clear_names}: {query:?}");
        assert!(
            !query.unsupported.is_empty(),
            "clear_names={clear_names}: {query:?}"
        );
        assert_eq!(
            query.scopes[0].span.is_some(),
            !clear_names,
            "clear_names={clear_names}: {query:?}"
        );
    }
}

#[test]
fn non_cursor_declarations_have_no_contained_query() {
    let sql = "DECLARE variable_cursor CURSOR FOR SELECT 1;";
    let mut statement = Parser::parse_sql(&PostgreSqlDialect {}, sql)
        .unwrap()
        .remove(0);
    let Statement::Declare { stmts, .. } = &mut statement else {
        panic!("fixture parses as DECLARE");
    };
    stmts[0].declare_type = None;
    stmts[0].for_query = None;
    let mut resolved = ResolvedQueries::new(sql, true);
    resolved.collect(&statement, &[], None, true);
    assert!(resolved.facts.is_empty());
}

#[test]
fn copy_table_root_uses_the_copy_token() {
    use sqlparser::tokenizer::Tokenizer;
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/copy-table-location.sql"
    ));
    let dialect = PostgreSqlDialect {};
    let statements = Parser::parse_sql(&dialect, sql).unwrap();
    let tokens = Tokenizer::new(&dialect, sql)
        .tokenize_with_location()
        .unwrap();
    let mut resolved = ResolvedQueries::new(sql, true);
    let start = tokens
        .iter()
        .find(|token| token.token.to_string() == "COPY")
        .unwrap()
        .span
        .start;
    resolved.collect(&statements[1], &tokens, Some(&start), true);
    let span = resolved.facts[0].scopes[0].span.as_ref().unwrap();
    assert_eq!(&sql[span.start.offset..span.end.offset], "COPY");
}
