//! INSERT projections consume the same prepared AST as other source facts.
use super::{
    expressions::{expression, identifier, name},
    locations::Locations,
    types::{
        PostgresSqlConflict, PostgresSqlConflictAction, PostgresSqlInsert,
        PostgresSqlInsertColumnSources,
    },
};
use sqlparser::ast::{self, Spanned};
use sqlparser::tokenizer::TokenWithSpan;
mod column_sources;
mod cte_projection;
pub(super) mod parsing;
mod provenance;
mod returning;
pub(super) mod source_projection;
pub(in crate::source) use returning::cte_column_sources;
pub(super) mod spans;
mod targets;
mod values;
use provenance::{provenance, supported_modifiers, syntax_complete};
pub(super) fn project(
    value: &ast::Insert,
    facts: Option<&parsing::ConflictFacts>,
    locations: &Locations<'_>,
    tokens: &[TokenWithSpan],
) -> PostgresSqlInsert {
    project_inner(value, facts, locations, false, tokens, &[])
}
pub(super) use cte_projection::project_cte_core;
pub(super) fn project_inner(
    value: &ast::Insert,
    facts: Option<&parsing::ConflictFacts>,
    locations: &Locations<'_>,
    cte_core: bool,
    tokens: &[TokenWithSpan],
    cte_predicates: &[parsing::CtePredicate],
) -> PostgresSqlInsert {
    let table = match &value.table {
        ast::TableObject::TableName(table) => Some(name(table)),
        _ => None,
    };
    let alias = value
        .table_alias
        .as_ref()
        .map(|alias| identifier(&alias.alias));
    let delimiters = spans::locate_delimiters(&spans::delimiters(tokens), locations);
    let items = (!cte_core).then_some(value.returning.as_deref()).flatten();
    let returning = returning::project(items, &delimiters, locations);
    let mut complete = table.is_some()
        && supported_modifiers(value)
        && (cte_core || returning.complete)
        && !facts.is_some_and(|facts| facts.unsupported_with);
    let source_span = facts.and_then(|facts| facts.source_span);
    let source = match value.source.as_ref().filter(|_| !cte_core) {
        None => super::types::PostgresSqlInsertSource::DefaultValues,
        Some(query) => match query.body.as_ref() {
            ast::SetExpr::Values(values) => {
                complete &= values::unmodified(query);
                super::types::PostgresSqlInsertSource::Values {
                    rows: values
                        .rows
                        .iter()
                        .map(|row| {
                            row.iter()
                                .map(|expr| spans::source_expression(expr, &delimiters, locations))
                                .collect()
                        })
                        .collect(),
                    span: locations.span(source_span.unwrap_or_else(|| query.span())),
                }
            }
            ast::SetExpr::Select(_)
            | ast::SetExpr::Query(_)
            | ast::SetExpr::SetOperation { .. } => {
                let facts = super::query::project(query, locations, tokens, cte_predicates);
                complete &= facts.complete;
                super::types::PostgresSqlInsertSource::Select {
                    query: Box::new(facts),
                    span: locations.span(source_span.unwrap_or_else(|| query.span())),
                }
            }
            _ => {
                complete = false;
                super::types::PostgresSqlInsertSource::Unsupported {
                    reason: "Unsupported INSERT source".into(),
                }
            }
        },
    };
    let column_sources = if cte_core {
        PostgresSqlInsertColumnSources::Unsupported {
            reason: super::types::PostgresSqlInsertColumnSourcesReason::CteSourceDelegated,
            branch_path: None,
            row_index: None,
            expected_columns: None,
            source_columns: None,
        }
    } else {
        column_sources::project(
            &value.columns,
            value.source.as_deref(),
            &source,
            &delimiters,
            locations,
        )
    };
    let on_conflict = match &value.on {
        Some(ast::OnInsert::OnConflict(conflict)) => {
            let target = targets::conflict(conflict.conflict_target.as_ref(), facts, locations);
            let action = match &conflict.action {
                ast::OnConflictAction::DoNothing => PostgresSqlConflictAction::DoNothing,
                ast::OnConflictAction::DoUpdate(update) => {
                    let assignments = update
                        .assignments
                        .iter()
                        .enumerate()
                        .map(|(index, assignment)| {
                            let (columns, single) = match &assignment.target {
                                ast::AssignmentTarget::ColumnName(column) => {
                                    (vec![name(column)], true)
                                }
                                ast::AssignmentTarget::Tuple(columns) => {
                                    (columns.iter().map(name).collect(), false)
                                }
                            };
                            let provenance =
                                provenance(&assignment.value, table.as_ref(), alias.as_ref());
                            let assignment_facts =
                                facts.and_then(|facts| facts.assignments.get(index));
                            let expression =
                                targets::value(&assignment.value, assignment_facts, locations);
                            let known = single && syntax_complete(&expression.root);
                            complete &= known;
                            let target = assignment_facts
                                .and_then(|facts| facts.target.as_ref())
                                .map(|target| targets::project(target, locations));
                            super::types::PostgresSqlInsertAssignment {
                                columns,
                                target,
                                expression,
                                provenance,
                                span: locations.span(
                                    assignment_facts
                                        .map(|facts| facts.span)
                                        .unwrap_or_else(|| assignment.span()),
                                ),
                                complete: known,
                            }
                        })
                        .collect();
                    PostgresSqlConflictAction::DoUpdate {
                        assignments,
                        predicate: update.selection.as_ref().map(|expr| {
                            Box::new(
                                match facts.and_then(|facts| facts.action_predicate.as_ref()) {
                                    Some((span, delimiters)) => {
                                        spans::expression(expr, *span, delimiters, locations)
                                    }
                                    None => expression(expr, locations),
                                },
                            )
                        }),
                    }
                }
            };
            let conflict_span = facts
                .and_then(|f| f.span)
                .unwrap_or_else(|| conflict.span());
            Some(PostgresSqlConflict {
                target,
                predicate: facts
                    .and_then(|facts| facts.predicate.as_ref())
                    .map(|expr| targets::located(expr, locations)),
                action,
                span: locations.span(conflict_span),
            })
        }
        None => None,
        _ => {
            complete = false;
            None
        }
    };
    PostgresSqlInsert {
        table,
        alias,
        columns: value.columns.iter().map(name).collect(),
        columns_omitted: value.columns.is_empty(),
        column_sources,
        source,
        on_conflict,
        returning: returning.items,
        span: locations.span(value.span()),
        complete,
        diagnostics: returning::diagnostics(complete, value, locations),
    }
}
pub(super) use values::unmodified as values_unmodified;
