use super::{key, lateral::RowDependencies, Bindings};
use crate::fx::FxHashMap;
use crate::idents::{ident_key, relation_part_key};
use crate::statement_facts::{SqlQualifiedViewKey, SqlViewKeyDependencies};
use crate::statements::keyed_lookups::view_uses::refs::qualified::record_candidate_column;
use sqlparser::ast::{JoinConstraint, JoinOperator};
use std::{collections::BTreeMap, ops::Range, sync::Arc};

pub(in super::super) type UsingSources = BTreeMap<String, Vec<UsingSource>>;

mod natural;
mod source;
pub(super) use source::keep_unmerged_left;
pub(in super::super) use source::UsingSource;

impl Bindings<'_> {
    pub(super) fn record_using(
        &mut self,
        indices: Range<usize>,
        operand: &super::natural::JoinColumns,
        columns: &[String],
        id_dependencies: impl Fn(usize) -> Option<SqlViewKeyDependencies>,
        merged: &UsingSources,
    ) -> UsingSources {
        let mut operand_sources = None;
        let mut sources = UsingSources::new();
        for column in columns {
            let merged = merged.get(column);
            let mut inputs = merged.cloned().unwrap_or_default();
            if merged.is_none_or(|sources| catalog_only(sources))
                && !operand.peers.known_columns.contains(column)
            {
                let merged_indices: crate::fx::FxHashSet<_> =
                    inputs.iter().map(|source| source.index).collect();
                inputs.extend(
                    operand_sources
                        .get_or_insert_with(|| {
                            self.using_operand_sources(indices.clone(), operand, false)
                        })
                        .iter()
                        .filter(|source| !merged_indices.contains(&source.index))
                        .cloned(),
                );
            }
            for source in &inputs {
                let candidate = &mut self.candidates[source.index];
                if column == "id" {
                    if let Some(schema) = id_dependencies(source.index) {
                        record_id_key(candidate, source, schema);
                    }
                } else if source.is_sole() {
                    candidate.other_use = true;
                } else {
                    record_candidate_column(candidate, column);
                }
            }
            sources.insert(column.clone(), inputs);
        }
        sources
    }

    pub(super) fn register_using_alias(
        &mut self,
        constraint: &JoinConstraint,
        sources: &UsingSources,
        dependencies: &FxHashMap<String, RowDependencies>,
    ) {
        let JoinConstraint::UsingAlias(_, alias) = constraint else {
            return;
        };
        let qualifier = relation_part_key(&ident_key(alias));
        self.scope.bindings.insert(qualifier.clone(), None);
        let columns = sources
            .keys()
            .map(|column| {
                (
                    column.clone(),
                    dependencies.get(column).cloned().unwrap_or_default(),
                )
            })
            .collect();
        let output =
            super::lateral::LateralDependencies::with_columns(RowDependencies::default(), columns);
        if !output.all.is_empty() {
            self.scope
                .lateral_outputs
                .insert(qualifier.clone(), Arc::new(output));
        }
        self.scope
            .using_aliases
            .insert(qualifier, Arc::new(sources.clone()));
    }
}

fn record_id_key(
    candidate: &mut super::Candidate,
    source: &UsingSource,
    dependencies: SqlViewKeyDependencies,
) {
    if candidate.key_proof == key::KeyProof::Qualified || !source.preserves_id_equality {
        return;
    }
    if !dependencies.is_empty() {
        candidate.qualified_peer_keys.push(SqlQualifiedViewKey {
            peer_relations: Vec::new(),
            dependencies,
            bare_id: (!source.is_sole()).then(|| source.read("id")),
        });
    } else if source.is_sole() {
        candidate.key_proof = key::KeyProof::Qualified;
    } else {
        let read = source.read("id");
        if !candidate.column_keys.contains(&read) {
            candidate.column_keys.push(read);
        }
    }
}

pub(super) fn finish_merged_ids(
    bindings: &mut Bindings<'_>,
    sources: &mut UsingSources,
    right_start: usize,
    peers: (&super::natural::JoinColumns, &super::natural::JoinColumns),
    constraint: Option<&JoinConstraint>,
    dependencies: &FxHashMap<String, RowDependencies>,
) {
    let natural = matches!(constraint, Some(JoinConstraint::Natural));
    let (left_preserves, right_preserves) = (
        peers.0.preserves_peer_id_equality(natural),
        peers.1.preserves_peer_id_equality(natural),
    );
    for source in sources.get_mut("id").into_iter().flatten() {
        source.preserves_id_equality &= if source.index < right_start {
            right_preserves
        } else {
            left_preserves
        };
    }
    if let Some(constraint) = constraint {
        bindings.register_using_alias(constraint, sources, dependencies);
    }
}

pub(super) fn append_outputs(left: &mut UsingSources, right: UsingSources) {
    use std::collections::btree_map::Entry;
    for (column, mut sources) in right {
        match left.entry(column) {
            Entry::Vacant(entry) => {
                entry.insert(sources);
            }
            Entry::Occupied(mut entry) => {
                let existing = entry.get_mut();
                match (catalog_only(existing), catalog_only(&sources)) {
                    (true, false) => *existing = sources,
                    (false, true) => {}
                    _ => existing.append(&mut sources),
                }
            }
        }
    }
}

pub(in super::super) fn catalog_only(sources: &[UsingSource]) -> bool {
    !sources.is_empty() && sources.iter().all(UsingSource::requires_catalog)
}

pub(super) fn merged_sources(
    join: &JoinOperator,
    mut left: UsingSources,
    right: UsingSources,
) -> UsingSources {
    match join {
        JoinOperator::Left(_) | JoinOperator::LeftOuter(_) => left,
        JoinOperator::Right(_) | JoinOperator::RightOuter(_) => right,
        _ => {
            for (column, sources) in right {
                left.entry(column).or_default().extend(sources);
            }
            left
        }
    }
}

#[cfg(test)]
mod tests;
