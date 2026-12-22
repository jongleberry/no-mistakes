use super::super::super::findings::{CollectedOrigins, DeferredPart, DeferredPolicy};
use super::super::registries::ConstArrays;
use super::super::scopes::LexicalScopes;
use super::detect::is_static_csp_policy_string;
use super::eval::{eval_csp_array_elements, eval_csp_expr, CspEval};
use super::join::{try_eval_join_call, JoinEval};
use super::{has_overlapping_directives, CspExprResult};
use no_mistakes_ts_analysis::text::line_number;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpression, Expression};

#[must_use]
pub(super) enum PolicyValue {
    Resolved(Vec<String>),
    Deferred {
        resolved: Vec<String>,
        deferred: Vec<Vec<DeferredPart>>,
    },
    Unanalyzable,
}

pub(super) fn commit_policy_value(
    value: PolicyValue,
    span_start: u32,
    source: &str,
    out: &mut CollectedOrigins,
) -> CspExprResult {
    match value {
        PolicyValue::Resolved(strings) => {
            out.csp_strings.extend(strings);
            CspExprResult::Resolved
        }
        PolicyValue::Deferred { resolved, deferred } => {
            out.csp_strings.extend(resolved);
            let line = line_number(source, span_start);
            for parts in deferred {
                out.deferred_policies.push(DeferredPolicy {
                    line,
                    parts,
                    require_policy: true,
                });
            }
            CspExprResult::Resolved
        }
        PolicyValue::Unanalyzable => CspExprResult::Unanalyzable(span_start),
    }
}

pub(super) fn eval_policy_value(
    expr: &Expression<'_>,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> PolicyValue {
    let inner = unwrap_ts_wrappers(expr);
    if let Expression::ArrayExpression(array) = inner {
        return eval_policy_array(array, arrays, scopes);
    }
    if let Expression::CallExpression(call) = inner {
        if let Some(join) = try_eval_join_call(call, arrays, scopes, false) {
            return match join {
                JoinEval::Resolved(vals) => resolved_if_all_policies(vals),
                JoinEval::Deferred { parts, .. } => PolicyValue::Deferred {
                    resolved: Vec::new(),
                    deferred: vec![parts],
                },
                JoinEval::Unanalyzable | JoinEval::Ignored => PolicyValue::Unanalyzable,
            };
        }
    }
    match eval_csp_expr(inner, arrays, scopes) {
        Some(CspEval::Resolved(vals)) => resolved_if_all_policies(vals),
        Some(CspEval::Deferred(parts)) => PolicyValue::Deferred {
            resolved: Vec::new(),
            deferred: vec![parts],
        },
        None => PolicyValue::Unanalyzable,
    }
}

fn eval_policy_array(
    array: &ArrayExpression<'_>,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> PolicyValue {
    let Some(items) = eval_csp_array_elements(array, arrays, scopes)
        .into_iter()
        .collect::<Option<Vec<_>>>()
    else {
        return PolicyValue::Unanalyzable;
    };
    if items.is_empty() {
        return PolicyValue::Unanalyzable;
    }
    if items
        .iter()
        .all(|item| matches!(item, CspEval::Resolved(v) if v.len() == 1))
    {
        let plain: Vec<String> = items
            .into_iter()
            .map(|item| match item {
                CspEval::Resolved(mut v) => v.remove(0),
                CspEval::Deferred(_) => unreachable!(),
            })
            .collect();
        if !plain.iter().any(|s| is_static_csp_policy_string(s)) {
            return PolicyValue::Unanalyzable;
        }
        return if has_overlapping_directives(&plain) {
            PolicyValue::Resolved(
                plain
                    .into_iter()
                    .filter(|s| is_static_csp_policy_string(s))
                    .collect(),
            )
        } else {
            PolicyValue::Resolved(vec![plain.join("; ")])
        };
    }
    let mut resolved = Vec::new();
    let mut deferred = Vec::new();
    for item in items {
        match item {
            CspEval::Resolved(vals) => {
                if vals.is_empty() || !vals.iter().all(|v| is_static_csp_policy_string(v)) {
                    return PolicyValue::Unanalyzable;
                }
                resolved.extend(vals);
            }
            CspEval::Deferred(parts) => deferred.push(parts),
        }
    }
    if deferred.is_empty() {
        PolicyValue::Resolved(resolved)
    } else {
        PolicyValue::Deferred { resolved, deferred }
    }
}

fn resolved_if_all_policies(vals: Vec<String>) -> PolicyValue {
    if !vals.is_empty() && vals.iter().all(|v| is_static_csp_policy_string(v)) {
        PolicyValue::Resolved(vals)
    } else {
        PolicyValue::Unanalyzable
    }
}
