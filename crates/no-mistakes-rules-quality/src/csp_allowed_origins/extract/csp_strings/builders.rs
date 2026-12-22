use super::super::super::findings::{CollectedOrigins, DeferredPolicy};
use super::super::registries::ConstArrays;
use super::super::scopes::LexicalScopes;
use super::detect::{
    csp_header_object_value, expr_contains_csp_fragment, is_csp_header_name,
    is_static_csp_policy_string, object_is_csp_source_map,
};
use super::eval::{csp_array_evals, eval_csp_expr, eval_static_string, CspEval};
use super::join::{try_eval_join_call, JoinEval};
use super::CspExprResult;
use no_mistakes_ts_analysis::text::line_number;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, BinaryOperator, CallExpression, Expression, ObjectExpression};
use oxc_span::GetSpan;
use std::collections::HashSet;

pub(in super::super) fn try_collect_call(
    call: &CallExpression<'_>,
    source: &str,
    out: &mut CollectedOrigins,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> CspExprResult {
    if let Some(join_result) = try_eval_join_call(call, arrays, scopes) {
        return match join_result {
            JoinEval::Resolved(values) => {
                if values.iter().any(|v| is_static_csp_policy_string(v)) {
                    if !values.iter().all(|v| is_static_csp_policy_string(v)) {
                        return CspExprResult::Unanalyzable(call.span.start);
                    }
                    out.csp_strings.extend(values);
                }
                CspExprResult::Resolved
            }
            JoinEval::Deferred(parts) => {
                out.deferred_policies.push(DeferredPolicy {
                    line: line_number(source, call.span.start),
                    parts,
                });
                CspExprResult::Resolved
            }
            JoinEval::Unanalyzable => CspExprResult::Unanalyzable(call.span.start),
            JoinEval::Ignored => CspExprResult::Ignored,
        };
    }
    if let Some(span) = header_setter_unanalyzable_span(call, arrays, scopes) {
        return CspExprResult::Unanalyzable(span);
    }
    if call
        .arguments
        .iter()
        .any(|arg| arg_is_unresolvable_csp(arg, arrays, scopes))
    {
        CspExprResult::Unanalyzable(call.span.start)
    } else {
        CspExprResult::Ignored
    }
}

pub(in super::super) fn try_collect_object(
    obj: &ObjectExpression<'_>,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> CspExprResult {
    if object_is_csp_source_map(obj) {
        return CspExprResult::Unanalyzable(obj.span.start);
    }
    if let Some(value) = csp_header_object_value(obj) {
        if !is_resolvable_csp_expr(value, arrays, scopes) {
            return CspExprResult::Unanalyzable(value.span().start);
        }
    }
    CspExprResult::Ignored
}

pub(in super::super) fn is_dynamic_policy_candidate(
    expr: &Expression<'_>,
    resolved_bindings: &HashSet<String>,
) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::UnaryExpression(_) => false,
        Expression::TemplateLiteral(tpl) if tpl.expressions.is_empty() => false,
        Expression::BinaryExpression(bin) if bin.operator != BinaryOperator::Addition => false,
        Expression::Identifier(ident) => !resolved_bindings.contains(ident.name.as_str()),
        Expression::CallExpression(call)
            if call.arguments.is_empty()
                && matches!(
                    unwrap_ts_wrappers(&call.callee),
                    Expression::Identifier(id) if resolved_bindings.contains(id.name.as_str())
                ) =>
        {
            false
        }
        _ => true,
    }
}

fn header_setter_unanalyzable_span(
    call: &CallExpression<'_>,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> Option<u32> {
    if call.arguments.len() < 2 {
        return None;
    }
    let first = call.arguments[0].as_expression()?;
    if !eval_static_string(first).is_some_and(|name| is_csp_header_name(&name)) {
        return None;
    }
    let second = &call.arguments[1];
    match second.as_expression() {
        Some(value) if is_resolvable_csp_expr(value, arrays, scopes) => None,
        _ => Some(second.span().start),
    }
}

fn arg_is_unresolvable_csp(
    arg: &Argument<'_>,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> bool {
    match arg {
        Argument::SpreadElement(spread) => expr_contains_csp_fragment(&spread.argument),
        other => {
            let expr = other.to_expression();
            expr_contains_csp_fragment(expr) && !is_resolvable_csp_expr(expr, arrays, scopes)
        }
    }
}

fn is_resolvable_csp_expr(
    expr: &Expression<'_>,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> bool {
    let inner = unwrap_ts_wrappers(expr);
    if let Some(eval) = eval_csp_expr(inner, arrays, scopes) {
        return match eval {
            CspEval::Resolved(values) => {
                !values.is_empty() && values.iter().all(|v| is_static_csp_policy_string(v))
            }
            CspEval::Deferred(_) => true,
        };
    }
    match inner {
        Expression::ArrayExpression(array) => {
            csp_array_evals(array, arrays, scopes).is_some_and(|items| {
                items.iter().any(|item| match item {
                    CspEval::Resolved(vals) => vals.iter().any(|v| is_static_csp_policy_string(v)),
                    CspEval::Deferred(_) => true,
                })
            })
        }
        Expression::CallExpression(call) => match try_eval_join_call(call, arrays, scopes) {
            Some(JoinEval::Resolved(vals)) => {
                !vals.is_empty() && vals.iter().all(|v| is_static_csp_policy_string(v))
            }
            Some(JoinEval::Deferred(_)) => true,
            _ => false,
        },
        _ => false,
    }
}
