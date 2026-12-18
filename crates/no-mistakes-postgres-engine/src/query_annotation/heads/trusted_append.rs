use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ConditionalExpression, Expression};
/// The exact tag reference beneath single-argument static append links. Primitive receivers,
/// String.raw, concatenation, helper calls and aliases never establish trust.
pub fn tag<'a>(expression: &'a Expression<'a>) -> Option<Span> {
    tag_mode(expression, false)
}

pub fn tag_or_conditional<'a>(expression: &'a Expression<'a>) -> Option<Span> {
    tag_mode(expression, true)
}

fn tag_mode<'a>(mut expression: &'a Expression<'a>, conditional: bool) -> Option<Span> {
    let mut opaque_append = false;
    loop {
        expression = unwrap_ts_wrappers(expression);
        match expression {
            Expression::CallExpression(call) => {
                opaque_append |= super::append::literal_receiver(call).is_none();
                expression = super::append::prefix_receiver(call)?;
            }
            Expression::ConditionalExpression(branch) if conditional && opaque_append => {
                return conditional_tag(branch);
            }
            Expression::TaggedTemplateExpression(value) => {
                let Expression::Identifier(tag) = unwrap_ts_wrappers(&value.tag) else {
                    return None;
                };
                return Some((tag.span.start, tag.span.end));
            }
            _ => return None,
        }
    }
}

/// Every arm must use the same lexical tag name. Conditional expressions cannot
/// introduce a binding, so the shared name resolves to one owner in this scope.
fn conditional_tag<'a>(branch: &'a ConditionalExpression<'a>) -> Option<Span> {
    const MAX_CONDITIONAL_NODES: usize = 255;
    let mut remaining = MAX_CONDITIONAL_NODES;
    let mut pending = vec![&branch.alternate, &branch.consequent];
    let mut first: Option<(&str, Span)> = None;
    while let Some(expression) = pending.pop() {
        match unwrap_ts_wrappers(expression) {
            Expression::ConditionalExpression(branch) => {
                if remaining == 0 {
                    return None;
                }
                remaining -= 1;
                pending.push(&branch.alternate);
                pending.push(&branch.consequent);
            }
            Expression::TaggedTemplateExpression(value) => {
                let Expression::Identifier(tag) = unwrap_ts_wrappers(&value.tag) else {
                    return None;
                };
                let span = (tag.span.start, tag.span.end);
                match first {
                    Some((name, _)) if name != tag.name.as_str() => return None,
                    None => first = Some((tag.name.as_str(), span)),
                    _ => {}
                }
            }
            _ => return None,
        }
    }
    first.map(|(_, span)| span)
}

use super::{bindings::Bindings, syntax::Syntax, HeadProof, Span};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::module_facts::TypeScriptModuleFacts;
use std::collections::BTreeMap;

pub(super) fn import_ids(module: &TypeScriptModuleFacts) -> FxHashSet<usize> {
    module
        .imports
        .iter()
        .filter(|import| import.specifier == "sql-template-strings" && !import.type_only)
        .flat_map(|import| &import.bindings)
        .filter(|binding| {
            !binding.type_only
                && (binding.imported == "default"
                    || (binding.imported == "sql" && binding.local.eq_ignore_ascii_case("sql")))
        })
        .map(|binding| binding.binding_id)
        .collect()
}

pub(super) fn proofs(
    syntax: &Syntax,
    bindings: &Bindings<'_>,
    calls: &BTreeMap<Span, HeadProof>,
    candidates: &FxHashSet<Span>,
    low_candidates: Option<&FxHashSet<Span>>,
) -> (FxHashSet<Span>, FxHashMap<Span, HeadProof>) {
    if candidates.is_empty() && low_candidates.is_none_or(FxHashSet::is_empty) {
        return Default::default();
    }
    let mut legacy = FxHashSet::default();
    let mut prefix = FxHashMap::default();
    for call in &syntax.calls {
        let low = low_candidates.is_some_and(|spans| spans.contains(&call.span));
        let max = candidates.contains(&call.span);
        if !low && !max {
            continue;
        }
        let head = if low {
            syntax.effective_head(call, low_candidates.unwrap_or(candidates))
        } else {
            call.head
        };
        let prefix_proof = low
            .then(|| bindings.prefix_candidate(head, call.span, false))
            .flatten()
            .filter(|proof| *proof != HeadProof::Unproven);
        let legacy_prefix_proof = max
            .then(|| bindings.prefix_candidate(head, call.span, true))
            .flatten()
            .filter(|proof| *proof != HeadProof::Unproven);
        if prefix_proof.is_none()
            && legacy_prefix_proof.is_none()
            && !matches!(calls.get(&call.span), Some(HeadProof::Literal))
        {
            continue;
        }
        let key = match head.reference() {
            Some(reference) => {
                let Some(owner) = bindings.owner(reference) else {
                    continue;
                };
                if owner.imported {
                    continue;
                }
                (owner.span.start, owner.span.end)
            }
            None => call.span,
        };
        let Some(tag) = syntax.append_tags.get(&key) else {
            continue;
        };
        let Some(owner) = bindings.owner(*tag) else {
            continue;
        };
        if !owner.imported || !bindings.trusted_import(owner.id) {
            continue;
        }
        if let Some(proof) = prefix_proof {
            prefix.insert(call.span, proof);
        }
        if max
            && legacy_prefix_proof.is_none()
            && matches!(calls.get(&call.span), Some(HeadProof::Literal))
            && matches!(bindings.proof_legacy(head, call.span), HeadProof::Literal)
        {
            legacy.insert(call.span);
        }
    }
    (legacy, prefix)
}
