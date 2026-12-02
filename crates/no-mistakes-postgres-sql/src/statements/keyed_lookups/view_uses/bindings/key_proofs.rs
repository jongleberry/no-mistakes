use super::{key, Candidate, Scope};
use crate::fx::FxHashSet;
use crate::statement_facts::SqlQualifiedViewKey;
use crate::statements::keyed_lookups::view_uses::refs::bare::bare_read;
use sqlparser::ast::Expr;
use std::ops::Range;

mod merged;

pub(super) fn record_predicate(
    scope: &Scope,
    outer: &[Scope],
    predicate: &Expr,
    inputs: Range<usize>,
    constrained: Range<usize>,
    candidates: &mut [Candidate],
    id_refs: &mut FxHashSet<*const Expr>,
) {
    if inputs.is_empty() {
        return;
    }
    let allow_bare = scope
        .merged_using
        .get("id")
        .is_none_or(|sources| super::catalog_only(sources))
        && !scope.known_columns.contains("id")
        && !scope
            .join_outputs
            .values()
            .any(|output| output.known_columns.contains("id"));
    for input in &scope.physical_inputs {
        let Some(index) = input.candidate.filter(|index| inputs.contains(index)) else {
            continue;
        };
        let qualifiers = [input.qualifier.as_str(), input.relation.as_str()];
        let len = 1 + usize::from(scope.bindings.get(&input.relation) == Some(&Some(index)));
        let candidate = &mut candidates[index];
        let target = key::KeyTarget {
            qualifiers: &qualifiers[..len],
            unaliased: candidate.unaliased.as_deref(),
            allow_bare,
            depends_on_view: &|qualifier, column| depends_on(scope, index, qualifier, column),
            has_qualified_peer: &|qualifier| {
                scope.bindings.contains_key(qualifier)
                    || outer
                        .iter()
                        .rev()
                        .any(|scope| scope.bindings.contains_key(qualifier))
            },
        };
        let proof = key::proof(predicate, &target, id_refs);
        if !constrained.contains(&index) {
            continue;
        }
        let bare_id = || bare_read(std::slice::from_ref(scope), index, "id".into());
        if proof.key == key::KeyProof::Bare && scope.inputs > 1 {
            candidate.column_keys.push(bare_id());
        } else {
            candidate.key_proof = candidate.key_proof.max(proof.key);
        }
        candidate
            .qualified_peer_keys
            .extend(
                proof
                    .qualified_peers
                    .into_iter()
                    .map(|(key, peer_relations)| SqlQualifiedViewKey {
                        peer_relations,
                        bare_id: (key == key::KeyProof::Bare).then(bare_id),
                    }),
            );
    }
    for (qualifier, output) in &scope.join_outputs {
        if output.renamed
            || output.known_columns.contains("id")
            || output
                .merged_using
                .get("id")
                .is_some_and(|sources| !super::catalog_only(sources))
        {
            continue;
        }
        for &index in output
            .candidates
            .iter()
            .filter(|index| inputs.contains(index))
        {
            let target = key::KeyTarget {
                qualifiers: &[qualifier.as_str()],
                unaliased: None,
                allow_bare,
                depends_on_view: &|qualifier, column| depends_on(scope, index, qualifier, column),
                has_qualified_peer: &|_| false,
            };
            let proof = key::proof(predicate, &target, id_refs).key;
            if !constrained.contains(&index) {
                continue;
            }
            if proof == key::KeyProof::Bare {
                candidates[index].column_keys.push(bare_read(
                    std::slice::from_ref(scope),
                    index,
                    "id".into(),
                ));
            } else if proof == key::KeyProof::Qualified {
                if output.physical_inputs.len() == 1 && !output.opaque_input {
                    candidates[index].key_proof = key::KeyProof::Qualified;
                } else {
                    let peers = output
                        .physical_inputs
                        .iter()
                        .filter(|input| input.candidate != Some(index))
                        .map(|input| input.relation.clone())
                        .collect();
                    candidates[index].column_keys.push(
                        crate::statement_facts::SqlBareViewRowRead {
                            name: "id".into(),
                            scopes: vec![crate::statement_facts::SqlBareViewRowScope {
                                view_input: true,
                                known_peer_column: false,
                                peers,
                                aliased_peers: Vec::new(),
                                opaque_peer: output.opaque_input,
                            }],
                        },
                    );
                }
            }
        }
    }
    merged::record(
        scope,
        outer,
        predicate,
        inputs,
        constrained,
        candidates,
        id_refs,
    );
}

fn depends_on(scope: &Scope, index: usize, qualifier: &str, column: &str) -> bool {
    scope
        .lateral_outputs
        .get(qualifier)
        .is_some_and(|dependencies| {
            dependencies
                .for_column(Some(column))
                .any(|candidate| *candidate == index)
        })
        || scope
            .using_aliases
            .get(qualifier)
            .and_then(|columns| columns.get(column))
            .is_some_and(|sources| sources.iter().any(|source| source.index == index))
        || scope.join_outputs.get(qualifier).is_some_and(|output| {
            if let Some(sources) = output.merged_using.get(column) {
                sources.iter().any(|source| source.index == index)
            } else {
                !output.known_columns.contains(column) && output.candidates.contains(&index)
            }
        })
}
