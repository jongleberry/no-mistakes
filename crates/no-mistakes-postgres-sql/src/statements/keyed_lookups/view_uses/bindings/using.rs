use super::{key, Bindings};
use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::{ident_key, relation_part_key};
use crate::statements::keyed_lookups::view_uses::refs::qualified::record_candidate_column;
use sqlparser::ast::{JoinConstraint, JoinOperator};
use std::{collections::BTreeMap, ops::Range, sync::Arc};

pub(in super::super) type UsingSources = BTreeMap<String, Vec<UsingSource>>;

mod source;
pub(in super::super) use source::UsingSource;

impl Bindings<'_> {
    pub(super) fn record_using(
        &mut self,
        indices: Range<usize>,
        operand: &super::natural::JoinColumns,
        columns: &[String],
        constrains_id: impl Fn(usize) -> bool,
        merged: &UsingSources,
    ) -> UsingSources {
        let mut operand_sources = None;
        let mut sources = UsingSources::new();
        for column in columns {
            let inputs = merged.get(column).cloned().unwrap_or_else(|| {
                if operand.peers.known_columns.contains(column) {
                    Vec::new()
                } else {
                    operand_sources
                        .get_or_insert_with(|| {
                            self.using_operand_sources(indices.clone(), operand, false)
                        })
                        .clone()
                }
            });
            for source in &inputs {
                let candidate = &mut self.candidates[source.index];
                if column == "id" {
                    if constrains_id(source.index)
                        && candidate.key_proof != key::KeyProof::Qualified
                    {
                        if source.is_sole() {
                            candidate.key_proof = key::KeyProof::Qualified;
                        } else {
                            let read = source.read(column);
                            if !candidate.column_keys.contains(&read) {
                                candidate.column_keys.push(read);
                            }
                        }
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

    pub(super) fn preserved_natural_sources(
        &self,
        indices: Range<usize>,
        preserved: &super::natural::JoinColumns,
        peer: &super::natural::JoinColumns,
        merged: &UsingSources,
    ) -> UsingSources {
        let mut conditional = None;
        peer.peers
            .known_columns
            .iter()
            .map(String::as_str)
            .chain(std::iter::once("id"))
            .filter_map(|column| {
                let sources = if let Some(sources) = merged.get(column) {
                    sources
                } else if preserved
                    .peers
                    .known_columns
                    .iter()
                    .any(|known| known == column)
                {
                    return None;
                } else {
                    let sources = conditional.get_or_insert_with(|| {
                        self.using_operand_sources(indices.clone(), preserved, true)
                    });
                    if sources.is_empty() {
                        return None;
                    }
                    sources
                };
                Some((column.to_owned(), sources.clone()))
            })
            .collect()
    }

    pub(super) fn register_using_alias(
        &mut self,
        constraint: &JoinConstraint,
        sources: &UsingSources,
        dependencies: &FxHashMap<String, FxHashSet<usize>>,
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
            super::lateral::LateralDependencies::with_columns(FxHashSet::default(), columns);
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
