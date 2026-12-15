use super::super::{parse_postgres_sql, parse_postgres_sql_lenient};
use sqlparser::ast::{SelectItem, SelectItemQualifiedWildcardKind, SetExpr, Statement};
use sqlparser::dialect::{AnsiDialect, MySqlDialect, PostgreSqlDialect};
use sqlparser::parser::Parser;

#[test]
fn parses_and_restores_parenthesized_row_wildcards_in_postgresql() {
    let cases = [
        "SELECT (w).* FROM widgets AS w",
        "SELECT ((w)).* FROM widgets AS w",
        "SELECT (ROW(NULL::uuid, 'label'::text)).*",
        "SELECT (NULL::uuid, 'label'::text).*",
        "SELECT DISTINCT ON (id) (w).* FROM widgets AS w",
        "SELECT id, (SELECT (w).* FROM widgets AS w LIMIT 1).* FROM widgets",
        "UPDATE widgets AS w SET label = 'ok' RETURNING (w).*",
        "INSERT INTO widgets (label) VALUES ('ok') RETURNING (widgets).*",
        "DELETE FROM widgets AS w RETURNING (w).*",
        "MERGE INTO widgets AS w USING src s ON w.id = s.id WHEN MATCHED THEN UPDATE SET label = s.label RETURNING (w).*",
    ];
    for sql in cases {
        let statements = parse_postgres_sql(sql).unwrap_or_else(|e| panic!("{sql}: {e}"));
        assert_eq!(statements.len(), 1, "{sql}");
        let has_expr_star = match &statements[0] {
            Statement::Query(query) => {
                let SetExpr::Select(select) = query.body.as_ref() else {
                    panic!("expected select for {sql}");
                };
                select.projection.iter().any(|item| {
                    matches!(
                        item,
                        SelectItem::QualifiedWildcard(SelectItemQualifiedWildcardKind::Expr(_), _)
                    )
                })
            }
            Statement::Update(u) => u.returning.as_ref().is_some_and(|items| {
                items.iter().any(|item| {
                    matches!(
                        item,
                        SelectItem::QualifiedWildcard(SelectItemQualifiedWildcardKind::Expr(_), _)
                    )
                })
            }),
            Statement::Insert(i) => i.returning.as_ref().is_some_and(|items| {
                items.iter().any(|item| {
                    matches!(
                        item,
                        SelectItem::QualifiedWildcard(SelectItemQualifiedWildcardKind::Expr(_), _)
                    )
                })
            }),
            Statement::Delete(d) => d.returning.as_ref().is_some_and(|items| {
                items.iter().any(|item| {
                    matches!(
                        item,
                        SelectItem::QualifiedWildcard(SelectItemQualifiedWildcardKind::Expr(_), _)
                    )
                })
            }),
            Statement::Merge(m) => matches!(
                &m.output,
                Some(sqlparser::ast::OutputClause::Returning { select_items, .. })
                if select_items.iter().any(|item| matches!(
                    item,
                    SelectItem::QualifiedWildcard(SelectItemQualifiedWildcardKind::Expr(_), _)
                ))
            ),
            _ => false,
        };
        assert!(has_expr_star, "expected Expr wildcard for {sql}");

        let lenient = parse_postgres_sql_lenient(sql);
        assert_eq!(lenient.len(), 1, "lenient failed for {sql}");
    }
}

#[test]
fn handles_collisions_invalid_positions_and_keeps_other_dialects_unchanged() {
    let collision = parse_postgres_sql("SELECT __nm_row_star_0, (w).* FROM widgets w").unwrap();
    assert_eq!(collision.len(), 1);
    let mut tokens = sqlparser::tokenizer::Tokenizer::new(
        &PostgreSqlDialect {},
        "SELECT __nm_row_star_0, (w).* FROM widgets w",
    )
    .tokenize_with_location()
    .unwrap();
    assert!(!super::prepare(&mut tokens).entries.is_empty());

    // Unparenthesized call.* is not PostgreSQL row-wildcard syntax.
    assert!(parse_postgres_sql("SELECT make_row().*").is_err());

    // Malformed inner expressions, trailing tokens, or leading parens are ignored or fail parse.
    assert!(parse_postgres_sql("SELECT (1 + ).*").is_err());
    assert!(parse_postgres_sql("SELECT (1 2).*").is_err());
    assert!(parse_postgres_sql("(w).*").is_err());

    // Parenthesized wildcard outside a projection list fails strict restore.
    assert!(parse_postgres_sql("SELECT a FROM t WHERE (w).* = 1").is_err());
    assert!(parse_postgres_sql("VALUES ((w).*)").is_err());
    assert!(parse_postgres_sql("VALUES (1, (w).*)").is_err());

    // Statements without RETURNING pass through restore unchanged.
    assert_eq!(
        parse_postgres_sql(
            "SELECT (w).* FROM widgets w; INSERT INTO widgets (label) VALUES ('ok')"
        )
        .unwrap()
        .len(),
        2
    );

    // Unscoped raw sqlparser dialects remain unaffected.
    assert!(Parser::parse_sql(&PostgreSqlDialect {}, "SELECT (w).* FROM widgets w").is_err());
    assert!(Parser::parse_sql(&AnsiDialect {}, "SELECT (w).* FROM widgets w").is_err());
    assert!(Parser::parse_sql(&MySqlDialect {}, "SELECT (w).* FROM widgets w").is_err());
}

#[test]
fn nested_row_wildcards_parse_once_per_site_in_linear_time() {
    let mut sql = String::from("SELECT (ROW(1)).*");
    for _ in 1..24 {
        sql = format!("SELECT (ROW(({sql}))).*");
    }
    let mut tokens = sqlparser::tokenizer::Tokenizer::new(&PostgreSqlDialect {}, &sql)
        .tokenize_with_location()
        .unwrap();
    let mut inner_calls = 0usize;
    let prepared = super::prepare_counted(&mut tokens, &mut inner_calls);
    assert_eq!(inner_calls, 24);
    assert_eq!(prepared.entries.len(), 1);
    let statements = parse_postgres_sql(&sql).unwrap_or_else(|e| panic!("depth 24 failed: {e}"));
    assert_eq!(statements.len(), 1);
    let Statement::Query(query) = &statements[0] else {
        panic!("expected query");
    };
    let SetExpr::Select(select) = query.body.as_ref() else {
        panic!("expected select");
    };
    assert!(matches!(
        select.projection.as_slice(),
        [SelectItem::QualifiedWildcard(
            SelectItemQualifiedWildcardKind::Expr(_),
            _
        )]
    ));

    // An unparseable outer expression preserves valid inner wildcards and still fails parse.
    assert!(parse_postgres_sql("SELECT (1 + , (SELECT (w).* FROM widgets w)).*").is_err());
    assert!(parse_postgres_sql("SELECT (1 + (SELECT (w).* FROM widgets w))").is_ok());
}
