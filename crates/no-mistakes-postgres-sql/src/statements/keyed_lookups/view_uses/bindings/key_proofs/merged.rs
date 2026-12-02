use super::{depends_on, key, Candidate, Scope};
use crate::fx::FxHashSet;
use sqlparser::ast::Expr;
use std::ops::Range;

pub(super) fn record(
    scope: &Scope,
    outer: &[Scope],
    predicate: &Expr,
    inputs: Range<usize>,
    constrained: Range<usize>,
    candidates: &mut [Candidate],
    id_refs: &mut FxHashSet<*const Expr>,
) {
    let outputs = scope
        .using_aliases
        .iter()
        .map(|(name, columns)| (Some(name.as_str()), columns.as_ref()))
        .chain(
            scope
                .join_outputs
                .iter()
                .map(|(name, output)| (Some(name.as_str()), output.merged_using.as_ref())),
        )
        .chain(std::iter::once((None, &scope.merged_using)));
    for (qualifier, columns) in outputs {
        let Some(sources) = columns.get("id") else {
            continue;
        };
        for source in sources
            .iter()
            .filter(|source| inputs.contains(&source.index))
        {
            let index = source.index;
            let candidate = &mut candidates[index];
            let target = key::KeyTarget {
                qualifiers: qualifier.as_slice(),
                unaliased: candidate.unaliased.as_deref(),
                allow_bare: qualifier.is_none(),
                depends_on_view: &|qualifier, column, conditions| {
                    depends_on(scope, index, qualifier, column, conditions)
                },
                has_local_qualified_peer: &|qualifier| scope.bindings.contains_key(qualifier),
                has_qualified_peer: &|qualifier| {
                    scope.bindings.contains_key(qualifier)
                        || outer
                            .iter()
                            .any(|scope| scope.bindings.contains_key(qualifier))
                },
                may_be_null_extended: &|qualifier, column, conditions| {
                    super::may_be_null_extended(scope, outer, qualifier, column, conditions)
                },
            };
            let proof = key::proof(predicate, &target, id_refs);
            if !constrained.contains(&index) {
                continue;
            }
            if proof.key != key::KeyProof::None {
                if source.is_sole() {
                    candidate.key_proof = key::KeyProof::Qualified;
                } else {
                    let read = source.read("id");
                    if !candidate.column_keys.contains(&read) {
                        candidate.column_keys.push(read);
                    }
                }
            }
            candidate
                .qualified_peer_keys
                .extend(proof.conditional.into_iter().map(|(_, conditions)| {
                    conditions.into_fact((!source.is_sole()).then(|| source.read("id")))
                }));
        }
    }
}
