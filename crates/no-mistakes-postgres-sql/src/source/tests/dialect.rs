use super::super::dialect::PostgresSourceDialect;
use super::super::{PostgresSqlAlterOperation as Operation, PostgresSqlStatementKind as Kind};
use super::{facts, fixture};
use sqlparser::dialect::{Dialect, PostgreSqlDialect, Precedence};
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

#[test]
fn source_dialect_matches_postgresql_except_on_conflict_alias() {
    let source = PostgresSourceDialect;
    let postgres = PostgreSqlDialect {};
    assert_eq!(source.dialect(), postgres.dialect());
    assert_eq!(
        source.identifier_quote_style("name"),
        postgres.identifier_quote_style("name")
    );
    assert_eq!(
        source.is_delimited_identifier_start('"'),
        postgres.is_delimited_identifier_start('"')
    );
    assert_eq!(
        source.is_identifier_start('雪'),
        postgres.is_identifier_start('雪')
    );
    assert_eq!(
        source.is_identifier_part('$'),
        postgres.is_identifier_part('$')
    );
    assert_eq!(
        source.supports_unicode_string_literal(),
        postgres.supports_unicode_string_literal()
    );
    assert_eq!(
        source.is_reserved_for_identifier(Keyword::SELECT),
        postgres.is_reserved_for_identifier(Keyword::SELECT)
    );
    assert_eq!(
        source.is_custom_operator_part('+'),
        postgres.is_custom_operator_part('+')
    );
    assert_eq!(
        source.supports_filter_during_aggregation(),
        postgres.supports_filter_during_aggregation()
    );
    assert_eq!(
        source.supports_group_by_expr(),
        postgres.supports_group_by_expr()
    );
    assert_eq!(
        source.supports_alter_user_as_alter_role(),
        postgres.supports_alter_user_as_alter_role()
    );
    assert_eq!(
        source.prec_value(Precedence::PlusMinus),
        postgres.prec_value(Precedence::PlusMinus)
    );
    assert_eq!(
        source.allow_extract_custom(),
        postgres.allow_extract_custom()
    );
    assert_eq!(
        source.allow_extract_single_quotes(),
        postgres.allow_extract_single_quotes()
    );
    assert_eq!(
        source.supports_create_index_with_clause(),
        postgres.supports_create_index_with_clause()
    );
    assert_eq!(
        source.supports_explain_with_utility_options(),
        postgres.supports_explain_with_utility_options()
    );
    assert_eq!(
        source.supports_listen_notify(),
        postgres.supports_listen_notify()
    );
    assert_eq!(
        source.supports_exclude_constraint(),
        postgres.supports_exclude_constraint()
    );
    assert_eq!(
        source.supports_factorial_operator(),
        postgres.supports_factorial_operator()
    );
    assert_eq!(
        source.supports_bitwise_shift_operators(),
        postgres.supports_bitwise_shift_operators()
    );
    assert_eq!(source.supports_comment_on(), postgres.supports_comment_on());
    assert_eq!(
        source.supports_load_extension(),
        postgres.supports_load_extension()
    );
    assert_eq!(
        source.supports_named_fn_args_with_colon_operator(),
        postgres.supports_named_fn_args_with_colon_operator()
    );
    assert_eq!(
        source.supports_named_fn_args_with_expr_name(),
        postgres.supports_named_fn_args_with_expr_name()
    );
    assert_eq!(
        source.supports_empty_projections(),
        postgres.supports_empty_projections()
    );
    assert_eq!(
        source.supports_nested_comments(),
        postgres.supports_nested_comments()
    );
    assert_eq!(
        source.supports_string_escape_constant(),
        postgres.supports_string_escape_constant()
    );
    assert_eq!(
        source.supports_numeric_literal_underscores(),
        postgres.supports_numeric_literal_underscores()
    );
    assert_eq!(
        source.supports_array_typedef_with_brackets(),
        postgres.supports_array_typedef_with_brackets()
    );
    assert_eq!(
        source.supports_geometric_types(),
        postgres.supports_geometric_types()
    );
    assert_eq!(
        source.supports_order_by_using_operator(),
        postgres.supports_order_by_using_operator()
    );
    assert_eq!(source.supports_set_names(), postgres.supports_set_names());
    assert_eq!(
        source.supports_alter_column_type_using(),
        postgres.supports_alter_column_type_using()
    );
    assert_eq!(
        source.supports_left_associative_joins_without_parens(),
        postgres.supports_left_associative_joins_without_parens()
    );
    assert_eq!(
        source.supports_notnull_operator(),
        postgres.supports_notnull_operator()
    );
    assert_eq!(
        source.supports_interval_options(),
        postgres.supports_interval_options()
    );
    assert_eq!(
        source.supports_insert_table_alias(),
        postgres.supports_insert_table_alias()
    );
    assert_eq!(
        source.supports_create_table_like_parenthesized(),
        postgres.supports_create_table_like_parenthesized()
    );
    assert_eq!(
        source.supports_select_wildcard_with_alias(),
        postgres.supports_select_wildcard_with_alias()
    );
    assert_eq!(
        source.supports_comma_separated_trim(),
        postgres.supports_comma_separated_trim()
    );
    assert_eq!(
        source.supports_xml_expressions(),
        postgres.supports_xml_expressions()
    );
    assert_eq!(
        source.supports_aliased_function_args(),
        postgres.supports_aliased_function_args()
    );
    assert_eq!(
        source.supports_comment_optimizer_hint(),
        postgres.supports_comment_optimizer_hint()
    );

    let mut source_alias = Parser::new(&source).try_with_sql("SELECT 1").unwrap();
    let mut postgres_alias = Parser::new(&postgres).try_with_sql("SELECT 1").unwrap();
    assert_eq!(
        source.is_table_alias(&Keyword::AS, &mut source_alias),
        postgres.is_table_alias(&Keyword::AS, &mut postgres_alias)
    );
    let source_expr = Parser::new(&source).try_with_sql("a + 1").unwrap();
    let postgres_expr = Parser::new(&postgres).try_with_sql("a + 1").unwrap();
    assert_eq!(
        format!("{:?}", source.get_next_precedence(&source_expr)),
        format!("{:?}", postgres.get_next_precedence(&postgres_expr))
    );

    let mut on_conflict = Parser::new(&source).try_with_sql("CONFLICT").unwrap();
    assert!(!source.is_select_item_alias(false, &Keyword::ON, &mut on_conflict));
    let mut explicit = Parser::new(&source).try_with_sql("CONFLICT").unwrap();
    let mut explicit_postgres = Parser::new(&postgres).try_with_sql("CONFLICT").unwrap();
    assert_eq!(
        source.is_select_item_alias(true, &Keyword::ON, &mut explicit),
        postgres.is_select_item_alias(true, &Keyword::ON, &mut explicit_postgres)
    );
}

#[test]
fn assignment_keeps_parenthesized_infix_precedence() {
    let source = PostgresSourceDialect;
    let mut parser = Parser::new(&source).try_with_sql("a := 1").unwrap();
    parser.next_token();
    assert_eq!(parser.peek_token_ref().token, Token::Assignment);
    let precedence = source.get_next_precedence(&parser).unwrap().unwrap();
    assert_eq!(precedence, source.prec_value(Precedence::PgOther));
}

#[test]
fn mixed_alter_rejects_incomplete_temporal_constraints() {
    let parsed = facts("table-ddl-review.sql");
    assert_eq!(parsed.diagnostics.len(), 2, "{parsed:?}");
    assert!(parsed
        .diagnostics
        .iter()
        .all(|d| d.message.contains("OVERLAPS")));
    assert_eq!(parsed.statements.len(), 1);
    assert!(matches!(parsed.statements[0].facts, Kind::Select { .. }));
}

#[test]
fn selective_delete_spans_and_index_parameter_identity_preserve_source_distinctions() {
    let file = "table-ddl-review-clean.sql";
    let sql = fixture(file);
    let parsed = facts(file);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let Kind::CreateTable { constraints, .. } = &parsed.statements[0].facts else {
        panic!("expected CREATE TABLE")
    };
    let span = constraints[0].span.as_ref().unwrap();
    assert_eq!(
        &sql[span.start.offset..span.end.offset],
        "FOREIGN KEY (a) REFERENCES p(a) ON DELETE SET NULL (a)"
    );
    let Kind::AlterTable { operations, .. } = &parsed.statements[1].facts else {
        panic!("expected ALTER TABLE")
    };
    let Operation::AddConstraint { constraint, .. } = &operations[0] else {
        panic!("expected ADD FOREIGN KEY")
    };
    let span = constraint.span.as_ref().unwrap();
    assert_eq!(
        &sql[span.start.offset..span.end.offset],
        "FOREIGN KEY (a) REFERENCES p(a) ON DELETE SET DEFAULT /* action */ (a)"
    );
    let identity = |position: usize| {
        let Kind::CreateIndex { index } = &parsed.statements[position].facts else {
            panic!("expected CREATE INDEX")
        };
        &index.structural_identity
    };
    assert_eq!(identity(3), identity(4));
    assert_ne!(identity(3), identity(5));
    assert_ne!(identity(6), identity(7));
}

#[test]
fn table_ddl_preserves_typed_operations_and_index_facts() {
    let parsed = facts("table-ddl-clean.sql");
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.statements.len(), 91);
    let Kind::AlterTable { operations, .. } = &parsed.statements[0].facts else {
        panic!("expected ALTER TABLE")
    };
    assert!(matches!(&operations[..], [
        Operation::Other { sql },
        Operation::AddColumn { column },
        Operation::SetDefault { .. }
    ] if sql == "ALTER COLUMN a SET STATISTICS 100" && !column.nullable));
    assert!(
        matches!(&parsed.statements[2].facts, Kind::CreateTable { columns, .. } if !columns[0].nullable)
    );
    assert!(matches!(&parsed.statements[16].facts,
        Kind::AlterTable { operations, .. } if matches!(operations.as_slice(), [Operation::AlterColumnType { using: Some(_), .. }])));
    assert!(matches!(&parsed.statements[50].facts,
        Kind::CreateIndex { index } if index.unique && index.predicate.is_some() && !index.nulls_distinct));
    assert!(matches!(&parsed.statements[60].facts,
        Kind::Drop { drop } if drop.object_type == "INDEX" && drop.if_exists && drop.restrict && drop.names[0].sql == "i"));
    assert!(
        matches!(&parsed.statements[70].facts, Kind::CreateTable { constraints, .. }
        if constraints[0].columns.len() == 2 && constraints[0].referenced_columns.len() == 2)
    );
    assert!(matches!(&parsed.statements[78].facts,
        Kind::AlterTable { operations, .. } if matches!(operations.as_slice(),
            [Operation::AddConstraint { constraint, .. }] if constraint.on_delete.as_deref() == Some("SET NULL"))));
    let [Kind::CreateIndex { index: first }, Kind::CreateIndex { index: second }] =
        [&parsed.statements[87].facts, &parsed.statements[88].facts]
    else {
        panic!("expected parameterized operator classes")
    };
    assert_ne!(first.structural_identity, second.structural_identity);
    let class = first.keys[0].operator_class.as_ref().unwrap();
    assert_eq!(class.parts[0].identity, "gist_trgm_ops");
    assert!(!first.keys[0].ascending && !first.keys[0].nulls_first);
}

#[test]
fn incomplete_ddl_diagnoses_and_recovers_at_the_next_statement() {
    let parsed = facts("table-ddl.sql");
    assert_eq!(
        parsed.diagnostics.len(),
        20,
        "{:?} {:?}",
        parsed.statements,
        parsed.diagnostics
    );
    assert_eq!(parsed.statements.len(), 1);
    assert!(matches!(parsed.statements[0].facts, Kind::Select { .. }));
}
