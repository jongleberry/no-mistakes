use super::casts::{literal_cast, remove_cast};
use super::column_types::{column_exists, column_literal_type};
use super::{strip_contextual, LiteralType};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
use sqlparser::ast::{DataType, Expr, SelectItem, SetExpr, Statement, Value};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};
use std::collections::BTreeSet;

fn replay(sql: &str) -> SchemaState {
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[("objects.sql", &facts)])
}

fn view_state() -> SchemaState {
    replay(
        "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state);
        CREATE VIEW v AS SELECT state FROM rows_tbl;",
    )
}

fn rewrite_view(state: &mut SchemaState, definition: &str) {
    let relation = state
        .relations
        .get_mut(&("public".to_string(), "v".to_string()))
        .unwrap();
    relation.columns.clear();
    relation.view.as_mut().unwrap().definition = definition.to_string();
}

fn parse_expr(source: &str) -> Expr {
    let sql = format!("SELECT {source}");
    let mut statements = Parser::parse_sql(&PostgreSqlDialect {}, &sql).unwrap();
    let Statement::Query(query) = statements.remove(0) else {
        panic!("expected query");
    };
    let SetExpr::Select(select) = *query.body else {
        panic!("expected select");
    };
    let Some(SelectItem::UnnamedExpr(expression)) = select.projection.into_iter().next() else {
        panic!("expected projection expression");
    };
    expression
}

#[test]
fn literal_casts_require_a_literal_and_match_qualified_targets() {
    let state = replay("CREATE TYPE row_state AS ENUM ('queued');");
    let column_cast = parse_expr("state::row_state");
    assert_eq!(literal_cast(&column_cast, "public", &state), None);

    let qualified = parse_expr("'queued'::public.row_state");
    assert_eq!(
        literal_cast(&qualified, "public", &state),
        Some(LiteralType::Enum("public".into(), "row_state".into()))
    );

    let too_many_parts = parse_expr("'queued'::extra.public.row_state");
    let Expr::Cast {
        data_type: DataType::Custom(name, _),
        ..
    } = &too_many_parts
    else {
        panic!("expected custom cast type");
    };
    assert_eq!(name.0.len(), 3);
    assert_eq!(literal_cast(&too_many_parts, "public", &state), None);
}

#[test]
fn remove_cast_replaces_the_cast_with_its_inner_expression() {
    let mut expression = parse_expr("'queued'::row_state");
    remove_cast(&mut expression);
    let Expr::Value(value) = expression else {
        panic!("expected literal");
    };
    assert!(matches!(value.value, Value::SingleQuotedString(_)));
}

#[test]
fn contextual_evidence_strips_a_generated_literal_cast() {
    let state = replay(
        "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state);",
    );
    let mut statements = Parser::parse_sql(
        &PostgreSqlDialect {},
        "SELECT id FROM rows_tbl WHERE state <> 'queued'::row_state",
    )
    .unwrap();
    let mut exact = statements.clone();
    let found = strip_contextual(
        &mut exact,
        &mut statements,
        "public",
        &state,
        &BTreeSet::new(),
    );
    assert!(found.contains(&LiteralType::Enum("public".into(), "row_state".into())));
    assert!(!statements[0].to_string().contains("::row_state"));
}

#[test]
fn view_column_resolution_stops_at_recursion_and_missing_relations() {
    let state = view_state();
    let view = ("public".to_string(), "v".to_string());
    let missing = ("public".to_string(), "missing".to_string());
    assert_eq!(column_literal_type(&state, &view, "state", 8), None);
    assert!(!column_exists(&state, &view, "state", 8));
    assert_eq!(column_literal_type(&state, &missing, "state", 0), None);
    assert!(!column_exists(&state, &missing, "state", 0));
}

#[test]
fn unsupported_view_shapes_do_not_prove_output_columns() {
    for definition in [
        "SELECT 1; SELECT 2",
        "WITH x AS (SELECT 1 AS state) SELECT state FROM x",
        "VALUES (1)",
        "SELECT rows_tbl.state FROM rows_tbl, rows_tbl other",
        "SELECT rows_tbl.state FROM rows_tbl JOIN rows_tbl other ON true",
        "SELECT source.state FROM (SELECT state FROM rows_tbl) source",
    ] {
        let mut state = view_state();
        rewrite_view(&mut state, definition);
        let view = ("public".to_string(), "v".to_string());
        assert_eq!(
            column_literal_type(&state, &view, "state", 0),
            None,
            "{definition}"
        );
        assert!(!column_exists(&state, &view, "state", 0), "{definition}");
    }
}

#[test]
fn direct_view_projection_spellings_resolve_or_stop_conservatively() {
    for (definition, output, resolved) in [
        (
            "SELECT rows_tbl.state AS output FROM rows_tbl",
            "output",
            true,
        ),
        (
            "SELECT source.state AS output FROM rows_tbl AS source",
            "output",
            true,
        ),
        (
            "SELECT public.rows_tbl.state AS output FROM public.rows_tbl",
            "output",
            true,
        ),
        (
            "SELECT other.state AS output FROM rows_tbl",
            "output",
            false,
        ),
        (
            "SELECT rows_tbl.*, rows_tbl.state AS output FROM rows_tbl",
            "output",
            true,
        ),
        ("SELECT state AS renamed FROM rows_tbl", "state", false),
    ] {
        let mut state = view_state();
        rewrite_view(&mut state, definition);
        let view = ("public".to_string(), "v".to_string());
        assert_eq!(
            column_literal_type(&state, &view, output, 0).is_some(),
            resolved,
            "{definition}"
        );
    }
}
