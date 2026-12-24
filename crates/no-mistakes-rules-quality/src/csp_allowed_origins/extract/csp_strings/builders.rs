use super::super::super::findings::{CollectedOrigins, DeferredPolicy};
use super::super::registries::ConstArrays;
use super::super::scopes::LexicalScopes;
use super::detect::{
    call_has_csp_callee, csp_header_object_value, is_csp_header_name, is_static_csp_policy_string,
    object_is_csp_source_map,
};
use super::eval::eval_static_string;
use super::join::{try_eval_join_call, JoinEval};
use super::policy_value::{commit_policy_value, eval_policy_value, PolicyValue};
use super::report_only::{call_is_report_only, object_is_report_only, report_only_result};
use super::shape::{expr_contains_any_csp_fragment, expr_has_csp_policy_shape};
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
    if let Some(join_result) = try_eval_join_call(call, arrays, scopes, true) {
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
            JoinEval::Deferred {
                parts,
                require_policy,
            } => {
                out.deferred_policies.push(DeferredPolicy {
                    line: line_number(source, call.span.start),
                    parts,
                    require_policy,
                });
                CspExprResult::Resolved
            }
            JoinEval::Unanalyzable => CspExprResult::Unanalyzable(call.span.start),
            JoinEval::Ignored => CspExprResult::Ignored,
        };
    }
    if call_is_report_only(call) {
        return report_only_result(true, out);
    }
    if let Some(arg) = header_setter_value(call) {
        return match arg.as_expression() {
            Some(expr) => commit_policy_value(
                eval_policy_value(expr, arrays, scopes),
                expr.span().start,
                source,
                out,
            ),
            None => CspExprResult::Unanalyzable(arg.span().start),
        };
    }
    collect_csp_call_args(call, source, out, arrays, scopes)
}

pub(in super::super) fn try_collect_object(
    obj: &ObjectExpression<'_>,
    source: &str,
    out: &mut CollectedOrigins,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> CspExprResult {
    if object_is_csp_source_map(obj) {
        return CspExprResult::Unanalyzable(obj.span.start);
    }
    if let Some(value) = csp_header_object_value(obj) {
        return commit_policy_value(
            eval_policy_value(value, arrays, scopes),
            value.span().start,
            source,
            out,
        );
    }
    report_only_result(object_is_report_only(obj), out)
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

/// `headers.set("<header>", value)` for either CSP header.
pub(in super::super) fn sets_csp_header(call: &CallExpression<'_>) -> bool {
    call_is_report_only(call) || header_setter_value(call).is_some()
}

fn header_setter_value<'a>(call: &'a CallExpression<'a>) -> Option<&'a Argument<'a>> {
    if call.arguments.len() < 2 {
        return None;
    }
    let first = call.arguments[0].as_expression()?;
    eval_static_string(first)
        .is_some_and(|name| is_csp_header_name(&name))
        .then(|| &call.arguments[1])
}

fn collect_csp_call_args(
    call: &CallExpression<'_>,
    source: &str,
    out: &mut CollectedOrigins,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> CspExprResult {
    let is_csp_callee = call_has_csp_callee(call);
    let matches = |expr: &Expression<'_>| {
        if is_csp_callee {
            expr_contains_any_csp_fragment(expr)
        } else {
            expr_has_csp_policy_shape(expr)
        }
    };
    let mut resolved = Vec::new();
    let mut deferred = Vec::new();
    let mut saw_csp_arg = false;
    for arg in &call.arguments {
        match arg {
            Argument::SpreadElement(spread) => {
                if matches(&spread.argument) {
                    return CspExprResult::Unanalyzable(call.span.start);
                }
            }
            other => {
                let expr = other.to_expression();
                if !matches(expr) {
                    continue;
                }
                saw_csp_arg = true;
                match eval_policy_value(expr, arrays, scopes) {
                    PolicyValue::Resolved(vals) => resolved.extend(vals),
                    PolicyValue::Deferred {
                        resolved: res,
                        deferred: def,
                    } => {
                        resolved.extend(res);
                        deferred.extend(def);
                    }
                    PolicyValue::Unanalyzable => {
                        return CspExprResult::Unanalyzable(call.span.start)
                    }
                }
            }
        }
    }
    if !saw_csp_arg {
        return CspExprResult::Ignored;
    }
    let value = if deferred.is_empty() {
        PolicyValue::Resolved(resolved)
    } else {
        PolicyValue::Deferred { resolved, deferred }
    };
    commit_policy_value(value, call.span.start, source, out)
}
