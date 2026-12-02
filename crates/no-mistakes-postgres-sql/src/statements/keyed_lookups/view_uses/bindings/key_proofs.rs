use super::null_extension::may_be_null_extended;
use super::{key, Candidate, Scope};
use crate::fx::FxHashSet;
use crate::statement_facts::{SqlBareViewRowRead, SqlBareViewRowScope, SqlViewKeyDependencies};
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
            depends_on_view: &|qualifier, column, conditions| {
                depends_on(scope, index, qualifier, column, conditions)
            },
            has_qualified_peer: &|qualifier| {
                scope.bindings.contains_key(qualifier)
                    || outer
                        .iter()
                        .rev()
                        .any(|scope| scope.bindings.contains_key(qualifier))
            },
            may_be_null_extended: &|qualifier, column, conditions| {
                may_be_null_extended(scope, outer, qualifier, column, conditions)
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
            .extend(proof.conditional.into_iter().map(|(key, conditions)| {
                conditions.into_fact((key == key::KeyProof::Bare).then(bare_id))
            }));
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
                depends_on_view: &|qualifier, column, conditions| {
                    depends_on(scope, index, qualifier, column, conditions)
                },
                has_qualified_peer: &|_| false,
                may_be_null_extended: &|qualifier, column, conditions| {
                    may_be_null_extended(scope, outer, qualifier, column, conditions)
                },
            };
            let proof = key::proof(predicate, &target, id_refs);
            if !constrained.contains(&index) {
                continue;
            }
            let bare_id = |proof| {
                if proof == key::KeyProof::Bare {
                    Some(bare_read(std::slice::from_ref(scope), index, "id".into()))
                } else if output.physical_inputs.len() != 1 || output.opaque_input {
                    let mut level = SqlBareViewRowScope {
                        view_input: true,
                        opaque_peer: output.opaque_input,
                        ..SqlBareViewRowScope::default()
                    };
                    for input in output
                        .physical_inputs
                        .iter()
                        .filter(|input| input.candidate != Some(index))
                    {
                        input.record_peer(&mut level);
                    }
                    Some(SqlBareViewRowRead {
                        name: "id".into(),
                        scopes: vec![level],
                    })
                } else {
                    None
                }
            };
            let candidate = &mut candidates[index];
            if proof.key != key::KeyProof::None {
                if let Some(read) = bare_id(proof.key) {
                    candidate.column_keys.push(read);
                } else {
                    candidate.key_proof = key::KeyProof::Qualified;
                }
            }
            candidate.qualified_peer_keys.extend(
                proof
                    .conditional
                    .into_iter()
                    .map(|(key, conditions)| conditions.into_fact(bare_id(key))),
            );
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

fn depends_on(
    scope: &Scope,
    index: usize,
    qualifier: &str,
    column: &str,
    conditions: &mut SqlViewKeyDependencies,
) -> bool {
    if scope.bindings.get(qualifier) == Some(&Some(index))
        || scope.join_outputs.get(qualifier).is_some_and(|output| {
            output
                .column_candidates(Some(column))
                .any(|candidate| candidate == index)
        })
    {
        return true;
    }
    if let Some(sources) = scope
        .using_aliases
        .get(qualifier)
        .and_then(|columns| columns.get(column))
    {
        for source in sources.iter().filter(|source| source.index == index) {
            let Some(present) = source.column_presence(column) else {
                return true;
            };
            conditions.push(vec![present]);
        }
    }
    let Some(output) = scope.lateral_outputs.get(qualifier) else {
        return false;
    };
    if let Some(dependencies) = output.independence(column, index) {
        conditions.extend(dependencies);
        false
    } else {
        true
    }
}
