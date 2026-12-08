use super::range::collect_query;
use crate::statements::extract_sql_statement_facts;
use sqlparser::{ast::Statement, dialect::PostgreSqlDialect, parser::Parser};

fn range_sweeps(sql: &str) -> Vec<(usize, String, Vec<String>, Vec<String>)> {
    extract_sql_statement_facts(sql)
        .range_sweeps
        .into_iter()
        .map(|s| (s.line, s.table, s.range_columns, s.order_columns))
        .collect()
}

#[test]
fn extracts_limited_range_order_and_cursor_sweeps() {
    assert_eq!(
        range_sweeps("SELECT id FROM orders WHERE updated_at < $1 LIMIT $2;"),
        vec![(
            1,
            "orders".to_string(),
            vec!["updated_at".to_string()],
            vec![]
        )]
    );
    assert_eq!(
        range_sweeps("SELECT id FROM orders WHERE updated_at BETWEEN $1 AND $2 LIMIT $3;"),
        vec![(
            1,
            "orders".to_string(),
            vec!["updated_at".to_string()],
            vec![]
        )]
    );
    assert_eq!(
        range_sweeps(
            "SELECT id FROM orders WHERE (updated_at, id) > ($1, $2) ORDER BY updated_at, id LIMIT $3;"
        ),
        vec![(
            1,
            "orders".to_string(),
            vec!["id".to_string(), "updated_at".to_string()],
            vec!["id".to_string(), "updated_at".to_string()]
        )]
    );
    assert_eq!(
        range_sweeps("SELECT id FROM orders WHERE status = 'open' ORDER BY updated_at FETCH FIRST $1 ROWS ONLY;"),
        vec![(
            1,
            "orders".to_string(),
            vec![],
            vec!["updated_at".to_string()]
        )]
    );
    assert_eq!(
        range_sweeps("DECLARE cur CURSOR FOR SELECT id FROM orders WHERE updated_at >= $1 ORDER BY updated_at;"),
        vec![(
            1,
            "orders".to_string(),
            vec!["updated_at".to_string()],
            vec!["updated_at".to_string()]
        )]
    );
}

#[test]
fn extracts_joined_and_cte_range_sweeps_preserving_qualified_targets() {
    let sql = "WITH batch AS (SELECT o.id FROM orders o JOIN accounts a ON a.id = o.account_id WHERE o.updated_at > $1 ORDER BY o.updated_at LIMIT $2) SELECT id FROM batch;";
    assert_eq!(
        range_sweeps(sql),
        vec![(
            1,
            "orders".to_string(),
            vec!["updated_at".to_string()],
            vec!["updated_at".to_string()]
        )]
    );
}

#[test]
fn ignores_non_range_and_uncapped_queries() {
    assert!(range_sweeps("SELECT id FROM orders WHERE updated_at = $1 LIMIT 1;").is_empty());
    assert!(
        range_sweeps("SELECT id FROM orders WHERE updated_at > $1 ORDER BY updated_at;").is_empty()
    );
    assert!(range_sweeps("SELECT id FROM orders WHERE updated_at > $1 LIMIT 0;").is_empty());
    assert!(range_sweeps(
        "SELECT id FROM orders WHERE updated_at > $1 FETCH FIRST 10 PERCENT ROWS ONLY;"
    )
    .is_empty());
    assert!(range_sweeps(
        "SELECT id FROM orders WHERE updated_at > $1 FETCH FIRST 10 ROWS WITH TIES;"
    )
    .is_empty());

    let parsed = Parser::parse_sql(
        &PostgreSqlDialect {},
        "SELECT id FROM orders WHERE updated_at > $1 LIMIT $2;",
    )
    .unwrap();
    let Statement::Query(query) = &parsed[0] else {
        panic!("expected query");
    };
    let mut direct = Vec::new();
    collect_query(query, &[], &[], &mut direct);
    assert_eq!(direct.len(), 1);
    assert_eq!(direct[0].range_columns, vec!["updated_at".to_string()]);
}
