use super::super::super::findings::{
    CollectedOrigins, DeferredPart, DeferredPolicy, DeferredPolicyArray,
};
use super::super::registries::{ConstArrays, RegistryJoin};
use super::super::scopes::LexicalScopes;
use super::detect::{is_csp_directive_name, is_static_csp_policy_string, unwrap_join_array_target};
use super::eval::{combine_csp_parts, eval_csp_array_elements, eval_static_string, CspEval};
use super::shape::{array_has_csp_policy_shape, join_array_contains_csp_fragment};
use super::{has_overlapping_directives, CspExprResult};
use no_mistakes_ts_analysis::text::line_number;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpression, CallExpression, Expression};
use std::borrow::Cow;

fn eval_any_resolved(item: &CspEval, pred: fn(&str) -> bool) -> bool {
    matches!(item, CspEval::Resolved(values) if values.iter().any(|v| pred(v)))
}

pub(super) fn collect_array_policies(
    array: &ArrayExpression<'_>,
    evals: Vec<Option<CspEval>>,
    source: &str,
    out: &mut CollectedOrigins,
) -> CspExprResult {
    let has_unknown = evals.iter().any(Option::is_none);
    let is_policy_array = array_has_csp_policy_shape(array)
        || evals
            .iter()
            .flatten()
            .any(|item| eval_any_resolved(item, is_static_csp_policy_string));
    if has_unknown {
        let dir_first = evals
            .first()
            .and_then(Option::as_ref)
            .is_some_and(|item| eval_any_resolved(item, is_csp_directive_name));
        if is_policy_array || dir_first {
            return CspExprResult::Unanalyzable(array.span.start);
        }
        let items = evals.into_iter().flatten().collect();
        defer_array_candidates(array.span.start, items, true, source, out);
        return CspExprResult::Ignored;
    }
    let items: Vec<CspEval> = evals.into_iter().flatten().collect();
    if items
        .iter()
        .all(|i| matches!(i, CspEval::Resolved(v) if v.len() == 1))
    {
        return collect_plain_array(items, out);
    }
    if !is_policy_array {
        defer_array_candidates(array.span.start, items, false, source, out);
        return CspExprResult::Ignored;
    }
    collect_known_policy_elements(array.span.start, items, source, out)
}

fn collect_plain_array(items: Vec<CspEval>, out: &mut CollectedOrigins) -> CspExprResult {
    let plain: Vec<String> = items
        .into_iter()
        .map(|item| match item {
            CspEval::Resolved(mut v) => v.remove(0),
            CspEval::Deferred(_) => unreachable!(),
        })
        .collect();
    if plain.iter().any(|item| is_static_csp_policy_string(item)) {
        if has_overlapping_directives(&plain) {
            out.csp_strings
                .extend(plain.into_iter().filter(|s| is_static_csp_policy_string(s)));
        } else {
            out.csp_strings.push(plain.join("; "));
        }
    }
    CspExprResult::Resolved
}

fn defer_array_candidates(
    span_start: u32,
    items: Vec<CspEval>,
    has_unknown: bool,
    source: &str,
    out: &mut CollectedOrigins,
) {
    let deferred_elements: Vec<Vec<DeferredPart>> = items
        .into_iter()
        .filter_map(|item| match item {
            CspEval::Deferred(parts) => Some(parts),
            CspEval::Resolved(_) => None,
        })
        .collect();
    if !deferred_elements.is_empty() {
        out.deferred_policy_arrays.push(DeferredPolicyArray {
            line: line_number(source, span_start),
            deferred_elements,
            has_unknown,
        });
    }
}

fn collect_known_policy_elements(
    span_start: u32,
    items: Vec<CspEval>,
    source: &str,
    out: &mut CollectedOrigins,
) -> CspExprResult {
    let line = line_number(source, span_start);
    let mut new_strings = Vec::new();
    let mut new_deferred = Vec::new();
    for item in items {
        match item {
            CspEval::Resolved(values) => {
                if values.iter().any(|v| is_static_csp_policy_string(v)) {
                    if !values.iter().all(|v| is_static_csp_policy_string(v)) {
                        return CspExprResult::Unanalyzable(span_start);
                    }
                    new_strings.extend(values);
                }
            }
            CspEval::Deferred(parts) => new_deferred.push(DeferredPolicy {
                line,
                parts,
                require_policy: true,
            }),
        }
    }
    out.csp_strings.extend(new_strings);
    out.deferred_policies.extend(new_deferred);
    CspExprResult::Resolved
}

pub(super) enum JoinEval {
    Resolved(Vec<String>),
    Deferred {
        parts: Vec<DeferredPart>,
        require_policy: bool,
    },
    Unanalyzable,
    Ignored,
}

pub(super) fn try_eval_join_call(
    call: &CallExpression<'_>,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
    require_csp_fragment: bool,
) -> Option<JoinEval> {
    if let Some(joined) = arrays.eval_join(call) {
        return Some(match joined {
            RegistryJoin::Resolved(text) => JoinEval::Resolved(vec![text]),
            RegistryJoin::Deferred(parts) => JoinEval::Deferred {
                parts,
                require_policy: !require_csp_fragment,
            },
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
    let evals = eval_csp_array_elements(array, arrays, scopes);
    let allow_array = !require_csp_fragment
        || join_array_contains_csp_fragment(array)
        || evals
            .iter()
            .flatten()
            .any(|item| eval_any_resolved(item, is_static_csp_policy_string));
    if unfiltered {
        if let (Some(sep), Some(items)) = (separator, evals.into_iter().collect::<Option<Vec<_>>>())
        {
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
                    CspEval::Deferred(parts) if allow_array => JoinEval::Deferred {
                        parts,
                        require_policy: true,
                    },
                    CspEval::Deferred(_) => JoinEval::Ignored,
                });
            }
        }
    }
    Some(if allow_array {
        JoinEval::Unanalyzable
    } else {
        JoinEval::Ignored
    })
}
