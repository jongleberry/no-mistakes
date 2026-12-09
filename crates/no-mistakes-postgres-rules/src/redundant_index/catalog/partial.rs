use super::{indexes::usable, Diagnostic};
use no_mistakes_postgres_engine::{CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::bound_expr::conjuncts_of;
use no_mistakes_postgres_sql::idents::{ident_key, unwrap_expr};
use no_mistakes_postgres_sql::parse_postgres_expression;
use sqlparser::ast::Expr;
use std::collections::BTreeSet;

pub(super) fn vacuous_predicates(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    line: usize,
) -> Vec<Diagnostic> {
    let nonnull: BTreeSet<_> = table
        .columns
        .iter()
        .filter(|column| !column.nullable && known_non_row_type(&column.data_type))
        .map(|column| column.name.as_str())
        .collect();
    let mut diagnostics = Vec::new();
    for index in table.indexes.iter().filter(|index| {
        (index.state_unobserved || usable(index)) && index.attached_partition != Some(true)
    }) {
        let Some(predicate) = index.predicate.as_deref() else {
            continue;
        };
        let target = format!("{}.{}", table.name, index.name);
        let Some(predicate) = parse_postgres_expression(predicate) else {
            diagnostics.push(Diagnostic::unanalyzable_index(line, target.clone(), super::indexes::raw_index_target(&table.name, &index.name), format!(
                "{target}: cannot verify the partial-index predicate; regenerate the catalog or review its predicate.",
            )));
            continue;
        };
        let mut conjuncts = Vec::new();
        conjuncts_of(&predicate, &mut conjuncts);
        let vacuous: BTreeSet<_> = conjuncts
            .iter()
            .filter_map(|expr| match expr {
                Expr::IsNotNull(operand) => match unwrap_expr(operand) {
                    Expr::Identifier(ident) => Some(ident_key(ident)),
                    _ => None,
                },
                _ => None,
            })
            .filter(|column| nonnull.contains(column.as_str()))
            .collect();
        let location = catalog.migration_index_location(&table.name, &index.name);
        for column in vacuous {
            diagnostics.push(Diagnostic {
                line: location.map_or(line, |location| location.line),
                file: location.map(|location| location.file.clone()),
                message: format!(
                    "{target}: vacuous-partial-predicate — {column} is NOT NULL; remove its IS NOT NULL conjunct from the index predicate"
                ),
                target: target.clone(),
                allow_target: None,
                raw_target: Some(super::indexes::raw_index_target(&table.name, &index.name)),
            });
        }
    }
    diagnostics
}

fn known_non_row_type(name: &str) -> bool {
    name.ends_with("[]")
        || matches!(
            name,
            "bigint"
                | "boolean"
                | "bytea"
                | "date"
                | "double precision"
                | "integer"
                | "interval"
                | "json"
                | "jsonb"
                | "numeric"
                | "real"
                | "smallint"
                | "text"
                | "time with time zone"
                | "time without time zone"
                | "timestamp with time zone"
                | "timestamp without time zone"
                | "uuid"
        )
        || parameterized_scalar_type(name)
}

fn parameterized_scalar_type(name: &str) -> bool {
    use sqlparser::{ast::DataType, dialect::PostgreSqlDialect, parser::Parser, tokenizer::Token};
    let Ok(mut parser) = Parser::new(&PostgreSqlDialect {}).try_with_sql(name) else {
        return false;
    };
    matches!(
        parser.parse_data_type(),
        Ok(DataType::Numeric(_)
            | DataType::Time(_, _)
            | DataType::Timestamp(_, _)
            | DataType::Interval { .. }
            | DataType::Char(_)
            | DataType::Character(_)
            | DataType::CharVarying(_)
            | DataType::CharacterVarying(_)
            | DataType::Varchar(_))
    ) && parser.peek_token().token == Token::EOF
}
