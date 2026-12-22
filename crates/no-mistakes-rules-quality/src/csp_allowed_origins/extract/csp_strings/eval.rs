use super::super::super::findings::DeferredPart;
use super::super::super::finite::{combine_concat, FiniteExpr};
use super::super::registries::{ConstArrays, RegistryJoin};
use super::super::scopes::LexicalScopes;
use super::binary::{
    eval_csp_binary, is_csp_nonce_or_hash_slot, mark_deferred_nonce_slot, update_trailing,
};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, BinaryOperator, Expression, TemplateLiteral,
};
use std::borrow::Cow;

pub(super) enum CspEval {
    Resolved(Vec<String>),
    Deferred(Vec<DeferredPart>),
}

pub(in super::super) fn static_template_text<'a>(
    template: &'a TemplateLiteral<'a>,
) -> Option<Cow<'a, str>> {
    if !template.expressions.is_empty() {
        return None;
    }
    let quasi = template.quasis.first()?;
    quasi.value.cooked?;
    Some(no_mistakes_ts_facts::ast::template_quasi_text(quasi))
}

pub(in super::super) fn eval_static_string<'a>(
    expression: &'a Expression<'a>,
) -> Option<Cow<'a, str>> {
    match unwrap_ts_wrappers(expression) {
        Expression::StringLiteral(value) => Some(no_mistakes_ts_facts::ast::js_literal(value)),
        Expression::TemplateLiteral(template) => static_template_text(template),
        Expression::BinaryExpression(bin) if bin.operator == BinaryOperator::Addition => {
            let left = eval_static_string(&bin.left)?;
            let right = eval_static_string(&bin.right)?;
            Some(Cow::Owned(format!("{left}{right}")))
        }
        _ => None,
    }
}

pub(super) fn eval_csp_expr(
    expression: &Expression<'_>,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> Option<CspEval> {
    match unwrap_ts_wrappers(expression) {
        Expression::StringLiteral(value) => Some(CspEval::Resolved(vec![
            no_mistakes_ts_facts::ast::js_literal(value).into_owned(),
        ])),
        Expression::TemplateLiteral(template) => eval_csp_template(template, arrays, scopes),
        Expression::BinaryExpression(bin) if bin.operator == BinaryOperator::Addition => {
            eval_csp_binary(bin, arrays, scopes)
        }
        Expression::CallExpression(call) => match arrays.eval_join(call)? {
            RegistryJoin::Resolved(text) => Some(CspEval::Resolved(vec![text])),
            RegistryJoin::Deferred(parts) => Some(CspEval::Deferred(parts)),
        },
        Expression::Identifier(id) => {
            Some(finite_to_csp_eval(scopes.lookup(id.name.as_str())?.clone()))
        }
        Expression::ConditionalExpression(_) => {
            Some(finite_to_csp_eval(scopes.eval_finite(expression)?))
        }
        _ => None,
    }
}

pub(super) fn eval_csp_template(
    template: &TemplateLiteral<'_>,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> Option<CspEval> {
    if template.expressions.is_empty() {
        return static_template_text(template)
            .map(|text| CspEval::Resolved(vec![text.into_owned()]));
    }
    let mut parts = Vec::new();
    let mut trailing = String::new();
    for (idx, quasi) in template.quasis.iter().enumerate() {
        quasi.value.cooked?;
        let text = no_mistakes_ts_facts::ast::template_quasi_text(quasi).into_owned();
        if !text.is_empty() {
            trailing.push_str(&text);
            parts.push(CspEval::Resolved(vec![text]));
        }
        let Some(expr) = template.expressions.get(idx) else {
            break;
        };
        if let Some(mut eval) = eval_csp_expr(expr, arrays, scopes) {
            let in_nonce_slot = template
                .quasis
                .get(idx + 1)
                .filter(|q| q.value.cooked.is_some())
                .is_some_and(|next_quasi| {
                    let next_text = no_mistakes_ts_facts::ast::template_quasi_text(next_quasi);
                    is_csp_nonce_or_hash_slot(&trailing, &next_text)
                });
            if in_nonce_slot {
                mark_deferred_nonce_slot(&mut eval);
            }
            update_trailing(&mut trailing, &eval);
            parts.push(eval);
            continue;
        }
        let next_quasi = template.quasis.get(idx + 1)?;
        next_quasi.value.cooked?;
        let next_text = no_mistakes_ts_facts::ast::template_quasi_text(next_quasi);
        if is_csp_nonce_or_hash_slot(&trailing, &next_text) {
            trailing.push_str("placeholder");
            parts.push(CspEval::Resolved(vec!["placeholder".to_owned()]));
        } else {
            return None;
        }
    }
    combine_csp_parts(parts)
}

pub(super) fn combine_csp_parts(parts: Vec<CspEval>) -> Option<CspEval> {
    if parts.iter().any(|p| matches!(p, CspEval::Deferred(_))) {
        let mut out = Vec::new();
        for part in parts {
            match part {
                CspEval::Resolved(mut vals) if vals.len() == 1 => {
                    out.push(DeferredPart::Text(vals.remove(0)));
                }
                CspEval::Resolved(vals) => {
                    out.push(DeferredPart::Finite {
                        expr: FiniteExpr::Values(vals),
                        nonce_slot: false,
                    });
                }
                CspEval::Deferred(more) => out.extend(more),
            }
        }
        return Some(CspEval::Deferred(out));
    }
    let mut acc = vec![String::new()];
    for part in parts {
        let CspEval::Resolved(vals) = part else {
            unreachable!()
        };
        acc = combine_concat(&acc, &vals)?;
    }
    Some(CspEval::Resolved(acc))
}

pub(super) fn csp_array_evals(
    array: &ArrayExpression<'_>,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> Option<Vec<CspEval>> {
    let mut items = Vec::with_capacity(array.elements.len());
    for element in &array.elements {
        let ArrayExpressionElement::SpreadElement(_) = element else {
            let expr = element.as_expression()?;
            items.push(eval_csp_expr(expr, arrays, scopes)?);
            continue;
        };
        return None;
    }
    Some(items)
}

pub(super) fn unwrap_join_array_target<'a>(
    expr: &'a Expression<'a>,
) -> Option<(&'a ArrayExpression<'a>, bool)> {
    match unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(array) => Some((array, true)),
        Expression::CallExpression(call) => {
            let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee)
            else {
                return None;
            };
            if member.optional || member.property.name.as_str() != "filter" {
                return None;
            }
            match unwrap_ts_wrappers(&member.object) {
                Expression::ArrayExpression(array) => Some((array, false)),
                _ => None,
            }
        }
        _ => None,
    }
}

fn finite_to_csp_eval(expr: FiniteExpr) -> CspEval {
    match expr {
        FiniteExpr::Values(values) => CspEval::Resolved(values),
        other => CspEval::Deferred(vec![DeferredPart::Finite {
            expr: other,
            nonce_slot: false,
        }]),
    }
}
