use super::super::super::findings::DeferredPart;
use super::super::registries::ConstArrays;
use super::super::scopes::LexicalScopes;
use super::eval::{combine_csp_parts, eval_csp_expr, CspEval};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryExpression, BinaryOperator, Expression};

pub(super) fn eval_csp_binary(
    expr: &BinaryExpression<'_>,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) -> Option<CspEval> {
    let mut pieces = Vec::new();
    collect_add_pieces(&expr.left, &mut pieces, arrays, scopes);
    collect_add_pieces(&expr.right, &mut pieces, arrays, scopes);
    let mut parts = Vec::new();
    let mut trailing = String::new();
    for (idx, piece) in pieces.iter().enumerate() {
        match piece {
            Some(eval) => {
                let mut cloned = clone_csp_eval(eval);
                if let Some(Some(CspEval::Resolved(next_vals))) = pieces.get(idx + 1) {
                    if let [next] = next_vals.as_slice() {
                        if is_csp_nonce_or_hash_slot(&trailing, next) {
                            mark_deferred_nonce_slot(&mut cloned);
                        }
                    }
                }
                update_trailing(&mut trailing, &cloned);
                parts.push(cloned);
            }
            None => {
                let Some(Some(CspEval::Resolved(next_vals))) = pieces.get(idx + 1) else {
                    return None;
                };
                let [next] = next_vals.as_slice() else {
                    return None;
                };
                if is_csp_nonce_or_hash_slot(&trailing, next) {
                    trailing.push_str("placeholder");
                    parts.push(CspEval::Resolved(vec!["placeholder".to_owned()]));
                } else {
                    return None;
                }
            }
        }
    }
    combine_csp_parts(parts)
}

fn collect_add_pieces(
    expr: &Expression<'_>,
    pieces: &mut Vec<Option<CspEval>>,
    arrays: &ConstArrays,
    scopes: &LexicalScopes,
) {
    match unwrap_ts_wrappers(expr) {
        Expression::BinaryExpression(bin) if bin.operator == BinaryOperator::Addition => {
            collect_add_pieces(&bin.left, pieces, arrays, scopes);
            collect_add_pieces(&bin.right, pieces, arrays, scopes);
        }
        other => pieces.push(eval_csp_expr(other, arrays, scopes)),
    }
}

pub(super) fn update_trailing(trailing: &mut String, eval: &CspEval) {
    match eval {
        CspEval::Resolved(vals) if vals.len() == 1 => trailing.push_str(&vals[0]),
        _ => trailing.clear(),
    }
}

fn clone_csp_eval(eval: &CspEval) -> CspEval {
    match eval {
        CspEval::Resolved(vals) => CspEval::Resolved(vals.clone()),
        CspEval::Deferred(parts) => CspEval::Deferred(parts.clone()),
    }
}

pub(super) fn mark_deferred_nonce_slot(eval: &mut CspEval) {
    if let CspEval::Deferred(parts) = eval {
        if let [DeferredPart::Finite { nonce_slot, .. }] = parts.as_mut_slice() {
            *nonce_slot = true;
        }
    }
}

pub(super) fn is_csp_nonce_or_hash_slot(before: &str, after: &str) -> bool {
    let Some(rest_after) = after.strip_prefix('\'') else {
        return false;
    };
    if !rest_after.is_empty()
        && !rest_after.starts_with(|ch: char| ch.is_whitespace() || matches!(ch, ';' | ','))
    {
        return false;
    }
    let lower = before.to_ascii_lowercase();
    ["'nonce-", "'sha256-", "'sha384-", "'sha512-"]
        .iter()
        .any(|prefix| {
            lower.strip_suffix(prefix).is_some_and(|head| {
                head.is_empty()
                    || head.ends_with(|ch: char| ch.is_whitespace() || matches!(ch, ';' | ','))
            })
        })
}
