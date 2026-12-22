use super::super::super::findings::{CollectedOrigins, DeferredPart, DeferredPolicy};
use super::super::registries::{ConstArrays, RegistryJoin};
use super::super::scopes::LexicalScopes;
use super::detect::{
    array_contains_csp_fragment, expr_contains_csp_fragment, is_static_csp_policy_string,
};
use super::eval::{
    combine_csp_parts, csp_array_evals, eval_static_string, unwrap_join_array_target, CspEval,
};
use super::CspExprResult;
use no_mistakes_ts_analysis::text::line_number;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpression, CallExpression, Expression};
use std::borrow::Cow;

pub(super) fn collect_array_element_policies(
    array: &ArrayExpression<'_>,
    items: Vec<CspEval>,
    source: &str,
    out: &mut CollectedOrigins,
) -> CspExprResult {
    let mut emitted = false;
    let mut new_strings = Vec::new();
    let mut new_deferred = Vec::new();
    for (element, item) in array.elements.iter().zip(items) {
        match item {
            CspEval::Resolved(values) => {
                if values.iter().any(|v| is_static_csp_policy_string(v)) {
                    if !values.iter().all(|v| is_static_csp_policy_string(v)) {
                        return CspExprResult::Unanalyzable(array.span.start);
                    }
                    new_strings.extend(values);
                    emitted = true;
                }
            }
            CspEval::Deferred(parts) => {
                let has_fragment = element
                    .as_expression()
                    .is_some_and(expr_contains_csp_fragment);
                if has_fragment {
                    new_deferred.push(DeferredPolicy {
                        line: line_number(source, array.span.start),
                        parts,
                    });
                    emitted = true;
                }
            }
        }
    }
    if emitted {
        out.csp_strings.extend(new_strings);
        out.deferred_policies.extend(new_deferred);
        CspExprResult::Resolved
    } else if array_contains_csp_fragment(array) {
        CspExprResult::Unanalyzable(array.span.start)
    } else {
        CspExprResult::Ignored
    }
}

pub(super) enum JoinEval {
    Resolved(Vec<String>),
    Deferred(Vec<DeferredPart>),
    Unanalyzable,
    Ignored,
}

pub(super) fn try_eval_join_call(
    call: &CallExpression<'_>,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> Option<JoinEval> {
    if let Some(joined) = arrays.eval_join(call) {
        return Some(match joined {
            RegistryJoin::Resolved(text) => JoinEval::Resolved(vec![text]),
            RegistryJoin::Deferred(parts) => JoinEval::Deferred(parts),
        });
    }
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.optional || member.property.name.as_str() != "join" || call.arguments.len() > 1 {
        return None;
    }
    let (array, unfiltered) = unwrap_join_array_target(&member.object)?;
    let separator = match call.arguments.first() {
        None => Some(Cow::Borrowed(",")),
        Some(arg) => arg.as_expression().and_then(eval_static_string),
    };
    if unfiltered {
        if let (Some(sep), Some(items)) = (separator, csp_array_evals(array, arrays, scopes)) {
            let mut parts = Vec::new();
            for (idx, item) in items.into_iter().enumerate() {
                if idx > 0 {
                    parts.push(CspEval::Resolved(vec![sep.as_ref().to_owned()]));
                }
                parts.push(item);
            }
            if let Some(combined) = combine_csp_parts(parts) {
                return Some(match combined {
                    CspEval::Resolved(values) => JoinEval::Resolved(values),
                    CspEval::Deferred(deferred) => {
                        if array_contains_csp_fragment(array) {
                            JoinEval::Deferred(deferred)
                        } else {
                            JoinEval::Ignored
                        }
                    }
                });
            }
        }
    }
    if array_contains_csp_fragment(array) {
        Some(JoinEval::Unanalyzable)
    } else {
        Some(JoinEval::Ignored)
    }
}
