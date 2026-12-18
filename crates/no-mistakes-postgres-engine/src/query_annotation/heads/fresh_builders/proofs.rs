use super::{Bindings, HeadProof, Root, Span, Syntax};
use crate::fx::{FxHashMap, FxHashSet};
use crate::query_annotation::heads::syntax::Head;
use crate::query_annotation::heads::{effects, helper_heads};
use no_mistakes_ts_facts::module_facts::TypeScriptModuleFacts;

pub(super) fn collect(
    syntax: &Syntax,
    bindings: &Bindings<'_>,
    module: &TypeScriptModuleFacts,
    executors: &FxHashSet<Span>,
    deferred: &mut Vec<effects::Conditional>,
) -> Vec<(Span, HeadProof)> {
    let candidates = &syntax.fresh_builders;
    if candidates.declarations.is_empty() {
        return Vec::new();
    }
    let allowed = syntax
        .calls
        .iter()
        .filter_map(|call| match call.head {
            Head::Reference(reference) if executors.contains(&call.span) => Some((reference, call)),
            _ => None,
        })
        .collect::<FxHashMap<_, _>>();
    let pending = bindings
        .effects()
        .pending
        .iter()
        .map(|effect| (effect.builder, effect.span))
        .collect::<FxHashMap<_, _>>();
    let mut result = Vec::new();
    for binding in &module.bindings {
        let declaration = (binding.span.start, binding.span.end);
        let Some(initial) = candidates.declarations.get(&declaration) else {
            continue;
        };
        let Some(function) = initial.context.function else {
            continue;
        };
        if binding.imported
            || !binding.runtime
            || initial.context.repeated.is_some()
            || !bindings.declaration_safe(initial.span)
            || !trusted(&initial.root, syntax, bindings)
        {
            continue;
        }
        let mut calls = Vec::new();
        let mut required = Vec::new();
        let reference_spans = binding
            .references
            .iter()
            .filter(|usage| usage.runtime)
            .map(|usage| (usage.span.start, usage.span.end))
            .collect::<FxHashSet<_>>();
        let valid = binding
            .references
            .iter()
            .filter(|usage| usage.runtime)
            .all(|usage| {
                let reference = (usage.span.start, usage.span.end);
                if !bindings.declaration_safe(reference)
                    || syntax.assignments.unsupported_writes.contains(&reference)
                    || syntax
                        .contexts
                        .get(&reference)
                        .copied()
                        .flatten()
                        .map(|span| span.0)
                        != Some(function)
                {
                    return false;
                }
                if let Some(&write) = candidates.self_receiver_writes.get(&reference) {
                    return reference_spans.contains(&write);
                }
                if let Some(write) = syntax.assignments.writes.get(&reference) {
                    return write.context.function == Some(function)
                        && write.context.repeated.is_none()
                        && bindings.declaration_safe(write.span)
                        && candidates
                            .writes
                            .get(&reference)
                            .is_some_and(|root| trusted(root, syntax, bindings));
                }
                if let Some(call) = allowed.get(&reference) {
                    if call.context.repeated.is_some() || call.span.0 <= initial.span.1 {
                        return false;
                    }
                    calls.push(call.span);
                    return true;
                }
                if let Some(&span) = pending.get(&reference) {
                    required.push(span);
                    return true;
                }
                syntax.discarded_appends.contains(&reference)
                    || syntax.prefix_discarded_appends.contains(&reference)
                    || bindings.allowed_effect(reference)
            });
        if valid {
            if required.is_empty() {
                result.extend(calls.into_iter().map(|call| (call, HeadProof::Literal)));
            } else if !calls.is_empty() {
                deferred.push(effects::Conditional {
                    spans: calls,
                    required,
                });
            }
        }
    }
    result
}
pub(super) fn trusted(root: &Root, syntax: &Syntax, bindings: &Bindings<'_>) -> bool {
    root.tags.iter().all(|&tag| {
        bindings
            .owner(tag)
            .is_some_and(|owner| owner.imported && bindings.trusted_import(owner.id))
    }) && root.helpers.iter().all(|&reference| {
        let Some(owner) = bindings.owner(reference).filter(|owner| !owner.imported) else {
            return false;
        };
        let declaration = (owner.span.start, owner.span.end);
        let fresh_return = matches!(
            syntax
                .helper_returns
                .get(&declaration)
                .map(|summary| summary.head),
            Some(Head::Tag | Head::AppendTag | Head::AppendPrefixTag)
        );
        fresh_return
            && helper_heads::summary_proof(syntax, bindings, owner) == Some(HeadProof::Literal)
    })
}
