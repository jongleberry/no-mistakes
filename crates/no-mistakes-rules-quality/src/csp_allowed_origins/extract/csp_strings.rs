use super::super::findings::{CollectedOrigins, DeferredPolicy};
use super::super::CspDirective;
use super::registries::ConstArrays;
use super::scopes::LexicalScopes;
use no_mistakes_ts_analysis::text::line_number;
use oxc_ast::ast::{
    ArrayExpression, BinaryExpression, BinaryOperator, ConditionalExpression, LogicalExpression,
    TemplateLiteral,
};
use std::collections::BTreeSet;

mod binary;
mod builders;
mod detect;
mod eval;
mod join;

use binary::eval_csp_binary;
pub(super) use builders::{is_dynamic_policy_candidate, try_collect_call, try_collect_object};
use detect::{array_contains_csp_fragment, template_contains_csp_fragment};
pub(super) use detect::{
    expr_contains_csp_fragment, is_csp_identifier, is_static_csp_policy_string,
};
pub(super) use eval::eval_static_string;
use eval::{combine_csp_parts, csp_array_evals, eval_csp_template, CspEval};

pub(super) enum CspExprResult {
    Resolved,
    Unanalyzable(u32),
    Ignored,
}

pub(super) fn try_collect_array(
    array: &ArrayExpression<'_>,
    source: &str,
    out: &mut CollectedOrigins,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> CspExprResult {
    if let Some(items) = csp_array_evals(array, arrays, scopes) {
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
            if plain.iter().any(|item| is_static_csp_policy_string(item)) {
                if has_overlapping_directives(&plain) {
                    for item in plain {
                        if is_static_csp_policy_string(&item) {
                            out.csp_strings.push(item);
                        }
                    }
                } else {
                    out.csp_strings.push(plain.join("; "));
                }
            }
            return CspExprResult::Resolved;
        }
        let mut joined_parts = Vec::new();
        for (idx, item) in items.into_iter().enumerate() {
            if idx > 0 {
                joined_parts.push(CspEval::Resolved(vec!["; ".to_owned()]));
            }
            joined_parts.push(item);
        }
        if let Some(combined) = combine_csp_parts(joined_parts) {
            return record_csp_eval(
                combined,
                array_contains_csp_fragment(array),
                array.span.start,
                source,
                out,
            );
        }
    }
    if array_contains_csp_fragment(array) {
        CspExprResult::Unanalyzable(array.span.start)
    } else {
        CspExprResult::Ignored
    }
}

pub(super) fn try_collect_binary(
    expr: &BinaryExpression<'_>,
    source: &str,
    out: &mut CollectedOrigins,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> CspExprResult {
    if expr.operator != BinaryOperator::Addition {
        return CspExprResult::Ignored;
    }
    let has_fragment =
        expr_contains_csp_fragment(&expr.left) || expr_contains_csp_fragment(&expr.right);
    if let Some(combined) = eval_csp_binary(expr, arrays, scopes) {
        return record_csp_eval(combined, has_fragment, expr.span.start, source, out);
    }
    if has_fragment {
        CspExprResult::Unanalyzable(expr.span.start)
    } else {
        CspExprResult::Ignored
    }
}

pub(super) fn try_collect_template(
    template: &TemplateLiteral<'_>,
    source: &str,
    out: &mut CollectedOrigins,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> CspExprResult {
    let has_fragment = template_contains_csp_fragment(template);
    if let Some(value) = eval_csp_template(template, arrays, scopes) {
        return record_csp_eval(value, has_fragment, template.span.start, source, out);
    }
    if has_fragment {
        CspExprResult::Unanalyzable(template.span.start)
    } else {
        CspExprResult::Ignored
    }
}

pub(super) fn try_collect_conditional(cond: &ConditionalExpression<'_>) -> CspExprResult {
    if expr_contains_csp_fragment(&cond.consequent) || expr_contains_csp_fragment(&cond.alternate) {
        CspExprResult::Unanalyzable(cond.span.start)
    } else {
        CspExprResult::Ignored
    }
}

pub(super) fn try_collect_logical(logical: &LogicalExpression<'_>) -> CspExprResult {
    if expr_contains_csp_fragment(&logical.left) || expr_contains_csp_fragment(&logical.right) {
        CspExprResult::Unanalyzable(logical.span.start)
    } else {
        CspExprResult::Ignored
    }
}

fn record_csp_eval(
    eval: CspEval,
    has_fragment: bool,
    span_start: u32,
    source: &str,
    out: &mut CollectedOrigins,
) -> CspExprResult {
    match eval {
        CspEval::Resolved(values) => {
            if values.iter().any(|v| is_static_csp_policy_string(v)) {
                if !values.iter().all(|v| is_static_csp_policy_string(v)) {
                    return CspExprResult::Unanalyzable(span_start);
                }
                out.csp_strings.extend(values);
            }
            CspExprResult::Resolved
        }
        CspEval::Deferred(parts) => {
            if has_fragment {
                out.deferred_policies.push(DeferredPolicy {
                    line: line_number(source, span_start),
                    parts,
                });
                CspExprResult::Resolved
            } else {
                CspExprResult::Ignored
            }
        }
    }
}

fn has_overlapping_directives(items: &[String]) -> bool {
    let mut seen = BTreeSet::new();
    for item in items {
        let mut item_dirs = BTreeSet::new();
        for part in item.split(';') {
            if let Some(dir) = part.split_whitespace().next().and_then(CspDirective::parse) {
                item_dirs.insert(dir);
            }
        }
        for dir in item_dirs {
            if !seen.insert(dir) {
                return true;
            }
        }
    }
    false
}
