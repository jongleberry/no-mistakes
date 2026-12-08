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

#[test]
fn preserves_table_identity_alias_schema_and_join_unqualified_columns() {
    let quoted = extract_sql_statement_facts(
        r#"SELECT id FROM app."OrderEvents" WHERE "UpdatedAt" > $1 ORDER BY "UpdatedAt" LIMIT $2;"#,
    );
    assert_eq!(quoted.range_sweeps.len(), 1);
    assert_eq!(quoted.range_sweeps[0].table, r#"app."OrderEvents""#);
    assert_eq!(
        quoted.range_sweeps[0].range_columns,
        vec!["UpdatedAt".to_string()]
    );

    let aliased = extract_sql_statement_facts(
        "SELECT o.id FROM app.orders o WHERE orders.updated_at > $1 AND app.o.updated_at > $2 LIMIT $3;",
    );
    assert!(aliased.range_sweeps.is_empty());

    let wrong_schema = extract_sql_statement_facts(
        "SELECT id FROM app.orders WHERE other.orders.updated_at > $1 LIMIT $2;",
    );
    assert!(wrong_schema.range_sweeps.is_empty());

    let right_schema = extract_sql_statement_facts(
        "SELECT id FROM app.orders WHERE app.orders.updated_at > $1 LIMIT $2;",
    );
    assert_eq!(right_schema.range_sweeps.len(), 1);
    assert_eq!(
        right_schema.range_sweeps[0].range_columns,
        vec!["updated_at".to_string()]
    );

    let joined_bare = extract_sql_statement_facts(
        "SELECT o.id FROM orders o JOIN accounts a ON a.id = o.account_id WHERE updated_at > $1 ORDER BY updated_at LIMIT $2;",
    );
    assert_eq!(joined_bare.range_sweeps.len(), 2);
    assert_eq!(
        joined_bare.range_sweeps[0].unqualified_columns,
        vec!["updated_at".to_string()]
    );

    let bare_from_schema_col = extract_sql_statement_facts(
        "SELECT id FROM orders WHERE public.orders.updated_at > $1 LIMIT $2;",
    );
    assert_eq!(bare_from_schema_col.range_sweeps.len(), 1);
    assert_eq!(
        bare_from_schema_col.range_sweeps[0].schema_qualified_columns,
        vec![("public".to_string(), "updated_at".to_string())]
    );

    let aliased_schema_col = extract_sql_statement_facts(
        "SELECT o.id FROM orders o WHERE public.orders.updated_at > $1 LIMIT $2;",
    );
    assert!(aliased_schema_col.range_sweeps.is_empty());

    let positional_alias = extract_sql_statement_facts(
        "SELECT o.updated_at FROM orders AS o(updated_at, actual_time) WHERE o.updated_at > $1 LIMIT $2;",
    );
    assert_eq!(positional_alias.range_sweeps.len(), 1);
    assert!(positional_alias.range_sweeps[0].has_column_aliases);
}

#[test]
fn records_columns_wrapped_in_non_column_operands_as_opaque() {
    let opaque = |sql: &str| {
        extract_sql_statement_facts(sql).range_sweeps[0]
            .opaque_columns
            .clone()
    };
    let expected = vec!["updated_at".to_string()];
    assert_eq!(
        opaque("SELECT id FROM orders WHERE coalesce(updated_at, created_at) > $1 LIMIT $2;"),
        vec!["created_at".to_string(), "updated_at".to_string()]
    );
    assert_eq!(
        opaque("SELECT id FROM orders WHERE updated_at::date >= $1 LIMIT $2;"),
        expected
    );
    assert_eq!(
        opaque("SELECT id FROM orders WHERE updated_at + interval '1 day' < $1 LIMIT $2;"),
        expected
    );
    assert_eq!(
        opaque("SELECT id FROM orders WHERE status = 'a' ORDER BY lower(updated_at) LIMIT $1;"),
        expected
    );
    assert_eq!(
        opaque("SELECT lower(updated_at) AS u FROM orders WHERE status = 'a' ORDER BY u LIMIT $1;"),
        expected
    );
    assert!(opaque("SELECT id FROM orders WHERE updated_at > $1 LIMIT $2;").is_empty());
    assert!(extract_sql_statement_facts(
        "SELECT o.id FROM orders o WHERE coalesce(x.updated_at, now()) > $1 LIMIT $2;"
    )
    .range_sweeps
    .is_empty());
}
