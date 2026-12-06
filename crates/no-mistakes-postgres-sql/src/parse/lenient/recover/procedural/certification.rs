use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use sqlparser::tokenizer::TokenWithSpan;

use super::super::super::source::RelationRead;
use super::super::LocatedStatement;

mod verify;

pub(in super::super) fn recover_do_body(sql: &str) -> (Vec<LocatedStatement>, (bool, bool)) {
    let tokens = crate::parse::unicode::tokenize_escape_continuations(sql, false);
    let lexed = !sql.trim().is_empty() && !tokens.is_empty();
    let mut produced = super::filter_body(
        super::super::super::parse_with_sources(sql, true, false, true),
        !lexed,
    );
    let wrapper_complete = lexed && super::complete_wrapper(&tokens);
    let has_leaf_failure = produced.iter().any(|item| item.recovery_failure.is_some());
    let (projection, expressions_safe) = expression_projection(&tokens);
    if let Some(projection) = projection {
        produced.push(projection);
    }
    let produced_calls = collected_calls(&produced);
    let recovered_sites: FxHashSet<(usize, usize)> = produced_calls
        .iter()
        .map(|call| (call.line, call.column))
        .collect();
    let (omitted_safe, omitted_set_config) =
        verify::omitted_queries_status(&tokens, &produced, &recovered_sites);
    let has_set_config = omitted_set_config || has_executed_set_config(&produced);
    let all_projected = produced.iter().all(LocatedStatement::recovered_expression);
    // Keep leaf failures single-reported and retain schema-recognized wrappers.
    let recognized = lexed && ((wrapper_complete && !has_set_config) || has_leaf_failure);
    let relation_free =
        recognized && !has_set_config && expressions_safe && all_projected && omitted_safe;
    (produced, (recognized, relation_free))
}

fn has_executed_set_config(produced: &[LocatedStatement]) -> bool {
    let mut calls = Vec::new();
    for item in produced {
        calls.extend(item.recovered_functions.iter().cloned());
        if item.function_projection {
            crate::function_calls::collect_projected(
                &item.statement,
                &mut calls,
                item.synthetic_select,
            );
        } else if item.recovery_failure.is_none() {
            collect_setting_calls(
                &item.statement,
                item.chunk_tokens.as_deref().unwrap_or(&[]),
                &mut calls,
            );
        }
    }
    calls.iter().any(is_set_config)
}

fn collect_setting_calls(
    statement: &sqlparser::ast::Statement,
    tokens: &[TokenWithSpan],
    calls: &mut Vec<crate::SqlFunctionCallFact>,
) {
    use crate::source::{explain_execution, PostgresSqlExecution};
    use sqlparser::ast::Statement;
    match statement {
        Statement::Explain {
            analyze,
            query_plan,
            estimate,
            format,
            options,
            statement: inner,
            ..
        } => match explain_execution(
            *analyze,
            *query_plan,
            *estimate,
            *format,
            options.as_deref(),
        ) {
            PostgresSqlExecution::ExecutesForAnalysis | PostgresSqlExecution::Unknown => {
                collect_setting_calls(inner, tokens, calls);
            }
            PostgresSqlExecution::NonExecuting => {
                if let Statement::Execute { parameters, .. } = inner.as_ref() {
                    for param in parameters {
                        crate::function_calls::collect_expression(param, calls, None, false);
                    }
                }
            }
        },
        Statement::Prepare { .. } => {}
        other if !is_deferred_definition(other, tokens) => {
            crate::function_calls::collect(other, calls);
        }
        _ => {}
    }
}

fn is_deferred_definition(statement: &sqlparser::ast::Statement, tokens: &[TokenWithSpan]) -> bool {
    use sqlparser::ast::Statement;
    match statement {
        Statement::CreateView(view) => {
            !view.materialized || crate::parse::materialized_view_without_data(view, tokens)
        }
        Statement::CreateFunction(_)
        | Statement::CreateProcedure { .. }
        | Statement::CreateTrigger(_)
        | Statement::CreateRule(_) => true,
        _ => false,
    }
}

pub(super) fn is_set_config(call: &crate::SqlFunctionCallFact) -> bool {
    let parts = &call.name_parts;
    let is_name = |s: &String| s.eq_ignore_ascii_case("set_config");
    let is_catalog = |s: &String| s.eq_ignore_ascii_case("pg_catalog");
    match parts.as_slice() {
        [name] => is_name(name),
        [schema, name] | [_, schema, name] => is_catalog(schema) && is_name(name),
        _ => false,
    }
}

fn collected_calls(produced: &[LocatedStatement]) -> Vec<crate::SqlFunctionCallFact> {
    let mut calls = Vec::new();
    for item in produced {
        calls.extend(item.recovered_functions.iter().cloned());
        if item.function_projection {
            crate::function_calls::collect_projected(
                &item.statement,
                &mut calls,
                item.synthetic_select,
            );
        } else if item.recovery_failure.is_none() {
            crate::function_calls::collect(&item.statement, &mut calls);
        }
    }
    calls
}

fn expression_projection(tokens: &[TokenWithSpan]) -> (Option<LocatedStatement>, bool) {
    let mut state = super::BodyState::default();
    let mut functions = Vec::new();
    let mut safe = true;
    for chunk in super::super::super::chunks::located_chunks(tokens) {
        let (exprs, parsed) = super::lock_values::projected_values_checked(chunk, &mut state);
        safe &= parsed;
        for expression in exprs {
            if expression.visit_erased(&mut RelationRead).is_break() {
                safe = false;
            }
            crate::function_calls::collect_expression(&expression, &mut functions, None, false);
        }
    }
    safe &= !state.declarations;
    let projected = (!functions.is_empty()).then(|| {
        use sqlparser::ast::{DiscardObject, Statement};
        let mut projected = LocatedStatement::functions(
            Statement::Discard {
                object_type: DiscardObject::ALL,
            },
            false,
        );
        projected.recovered_functions = functions;
        projected
    });
    (projected, safe)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
