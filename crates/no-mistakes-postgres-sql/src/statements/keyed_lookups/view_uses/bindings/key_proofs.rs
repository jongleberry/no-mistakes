use super::{key, Candidate, Scope};
use crate::fx::FxHashSet;
use crate::statements::keyed_lookups::view_uses::refs::bare::bare_read;
use sqlparser::ast::Expr;
use std::ops::Range;

pub(super) fn record_predicate(
    scope: &Scope,
    predicate: &Expr,
    inputs: Range<usize>,
    constrained: Range<usize>,
    candidates: &mut [Candidate],
    id_refs: &mut FxHashSet<*const Expr>,
) {
    if inputs.is_empty() {
        return;
    }
    let allow_bare = !scope.known_columns.contains("id")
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
        };
        let proof = key::proof(predicate, &target, id_refs);
        if !constrained.contains(&index) {
            continue;
        }
        if proof == key::KeyProof::Bare && scope.inputs > 1 {
            candidate
                .column_keys
                .push(bare_read(std::slice::from_ref(scope), index, "id".into()));
        } else {
            candidate.key_proof = candidate.key_proof.max(proof);
        }
    }
    for (qualifier, output) in &scope.join_outputs {
        if output.renamed || output.known_columns.contains("id") {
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
            };
            let proof = key::proof(predicate, &target, id_refs);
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
                                opaque_peer: output.opaque_input,
                            }],
                        },
                    );
                }
            }
        }
    }
}

fn depends_on(scope: &Scope, index: usize, qualifier: &str, column: &str) -> bool {
    scope
        .lateral_outputs
        .get(qualifier)
        .is_some_and(|through| index < *through)
        || scope
            .using_aliases
            .get(qualifier)
            .and_then(|columns| columns.get(column))
            .is_some_and(|sources| sources.iter().any(|(candidate, _)| *candidate == index))
}
