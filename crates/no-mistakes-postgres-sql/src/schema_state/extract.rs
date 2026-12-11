//! Extract ordered `SqlSchemaEvent` records from sqlparser AST statements.
use super::events::{SqlQualifiedName, SqlSchemaEvent, SqlSchemaEventKind};
use super::model::SchemaCoverageCategory;
use sqlparser::ast::Statement;

mod alter;
mod auxiliary;
mod columns;
mod comment;
mod create;
mod index_attach;
mod index_rename;
mod names;
pub(super) use names::{ident_parts, qualified_name};
mod expression_details;
use expression_details::check_naming_column;

pub(crate) mod search_path;
mod statement;
mod table;
mod views;
pub use views::{view_query_evidence, ViewQueryEvidence};

pub(crate) fn record_statement(
    statement: &Statement,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    (line, column): (usize, usize),
    source_order: Vec<usize>,
    procedural_body: bool,
    out: &mut Vec<SqlSchemaEvent>,
) {
    let start = out.len();
    record_inner(statement, tokens, line, source_order, procedural_body, out);
    for event in &mut out[start..] {
        event.position_column = column;
    }
}

fn record_inner(
    statement: &Statement,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    line: usize,
    source_order: Vec<usize>,
    procedural_body: bool,
    out: &mut Vec<SqlSchemaEvent>,
) {
    if let Some(kind) = search_path::extract(statement) {
        out.push(SqlSchemaEvent::at(line, source_order, kind));
        return;
    }
    if views::record_sequence_owner(tokens, line, &source_order, out)
        || index_attach::record_utility(statement, tokens, line, &source_order, out)
    {
        return;
    }
    let auxiliary = auxiliary::events(statement, tokens);
    if !auxiliary.is_empty() {
        out.extend(auxiliary.into_iter().map(|event| {
            SqlSchemaEvent::at(
                line,
                source_order.clone(),
                SqlSchemaEventKind::Auxiliary(Box::new(event)),
            )
        }));
        return;
    }
    statement::record(statement, tokens, line, source_order, procedural_body, out);
}
