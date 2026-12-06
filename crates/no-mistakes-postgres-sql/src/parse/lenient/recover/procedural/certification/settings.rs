use super::super::super::LocatedStatement;
use crate::fx::FxHashMap;
use sqlparser::ast::{Expr, ObjectName, Statement};
use sqlparser::tokenizer::TokenWithSpan;

pub(super) fn has_executed_set_config(produced: &[LocatedStatement]) -> bool {
    let mut calls = Vec::new();
    let mut prepared = FxHashMap::default();
    for item in produced {
        calls.extend(item.recovered_functions.iter().cloned());
        if item.function_projection {
            crate::function_calls::collect_projected(
                &item.statement,
                &mut calls,
                item.synthetic_select,
            );
        } else if item.recovery_failure.is_none()
            && collect_setting_calls(
                &item.statement,
                item.chunk_tokens.as_deref().unwrap_or(&[]),
                &mut calls,
                &mut prepared,
            )
        {
            return true;
        }
    }
    calls.iter().any(is_set_config)
}

fn collect_setting_calls(
    statement: &Statement,
    tokens: &[TokenWithSpan],
    calls: &mut Vec<crate::SqlFunctionCallFact>,
    prepared: &mut FxHashMap<String, bool>,
) -> bool {
    use crate::source::{explain_execution, PostgresSqlExecution};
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
                if let Statement::Execute {
                    name,
                    parameters,
                    immediate,
                    ..
                } = inner.as_ref()
                {
                    collect_expr_calls(parameters, calls);
                    return !*immediate
                        && name
                            .as_ref()
                            .and_then(prepared_key)
                            .and_then(|key| prepared.get(&key).copied())
                            .unwrap_or(true);
                }
                collect_setting_calls(inner, tokens, calls, prepared)
            }
            PostgresSqlExecution::NonExecuting => {
                if let Statement::Execute { parameters, .. } = inner.as_ref() {
                    collect_expr_calls(parameters, calls);
                }
                false
            }
        },
        Statement::Prepare {
            name, statement, ..
        } => {
            let mut body_calls = Vec::new();
            let body_hit = collect_setting_calls(statement, tokens, &mut body_calls, prepared);
            let has_setting = body_hit || body_calls.iter().any(is_set_config);
            prepared
                .entry(crate::idents::ident_key(name))
                .and_modify(|existing| *existing |= has_setting)
                .or_insert(has_setting);
            false
        }
        Statement::Deallocate { .. } => false,
        Statement::Execute { parameters, .. } => {
            collect_expr_calls(parameters, calls);
            false
        }
        other if !is_deferred_definition(other, tokens) => {
            crate::function_calls::collect(other, calls);
            false
        }
        _ => false,
    }
}

fn collect_expr_calls(parameters: &[Expr], calls: &mut Vec<crate::SqlFunctionCallFact>) {
    for param in parameters {
        crate::function_calls::collect_expression(param, calls, None, false);
    }
}

fn prepared_key(name: &ObjectName) -> Option<String> {
    (name.0.len() == 1)
        .then(|| name.0.first().and_then(|part| part.as_ident()))
        .flatten()
        .map(crate::idents::ident_key)
}

fn is_deferred_definition(statement: &Statement, tokens: &[TokenWithSpan]) -> bool {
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

pub(in super::super) fn is_set_config(call: &crate::SqlFunctionCallFact) -> bool {
    let parts = &call.name_parts;
    let is_name = |s: &String| s.eq_ignore_ascii_case("set_config");
    let is_catalog = |s: &String| s.eq_ignore_ascii_case("pg_catalog");
    match parts.as_slice() {
        [name] => is_name(name),
        [schema, name] | [_, schema, name] => is_catalog(schema) && is_name(name),
        _ => false,
    }
}
