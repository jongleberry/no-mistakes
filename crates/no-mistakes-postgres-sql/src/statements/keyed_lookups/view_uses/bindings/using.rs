use super::{key, Bindings};
use crate::fx::FxHashMap;
use crate::idents::{ident_key, relation_part_key};
use crate::statement_facts::{SqlBareViewRowRead, SqlBareViewRowScope, SqlNaturalJoinPeers};
use crate::statements::keyed_lookups::view_uses::refs::qualified::record_candidate_column;
use sqlparser::ast::{JoinConstraint, JoinOperator};
use std::{collections::BTreeMap, ops::Range, sync::Arc};

pub(in super::super) type UsingSources = BTreeMap<String, Vec<UsingSource>>;

#[derive(Clone)]
pub(in super::super) struct UsingSource {
    pub(in super::super) index: usize,
    operand: Arc<UsingOperand>,
    own_relation: Option<usize>,
}

struct UsingOperand {
    relations: Vec<String>,
    unaliased_count: usize,
    opaque: bool,
    requires_catalog: bool,
}

impl UsingSource {
    pub(in super::super) fn is_sole(&self) -> bool {
        !self.operand.requires_catalog
            && !self.operand.opaque
            && self.operand.relations.len() == usize::from(self.own_relation.is_some())
    }

    pub(in super::super) fn read(&self, column: &str) -> SqlBareViewRowRead {
        let peers = self
            .operand
            .relations
            .iter()
            .take(self.operand.unaliased_count)
            .enumerate()
            .filter(|(index, _)| self.own_relation != Some(*index))
            .map(|(_, relation)| relation.clone())
            .collect();
        SqlBareViewRowRead {
            name: column.to_owned(),
            scopes: vec![SqlBareViewRowScope {
                view_input: true,
                known_peer_column: false,
                peers,
                opaque_peer: self.operand.opaque
                    || (self.operand.unaliased_count..self.operand.relations.len())
                        .any(|index| self.own_relation != Some(index)),
            }],
        }
    }
}

impl Bindings<'_> {
    pub(super) fn record_using(
        &mut self,
        indices: Range<usize>,
        operand: &SqlNaturalJoinPeers,
        columns: &[String],
        constrains_id: impl Fn(usize) -> bool,
        merged: &UsingSources,
    ) -> UsingSources {
        let mut operand_sources = None;
        let mut sources = UsingSources::new();
        for column in columns {
            let inputs = merged.get(column).cloned().unwrap_or_else(|| {
                if operand.known_columns.contains(column) {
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
        preserved: &SqlNaturalJoinPeers,
        peer: &SqlNaturalJoinPeers,
        merged: &UsingSources,
    ) -> UsingSources {
        let mut conditional = None;
        peer.known_columns
            .iter()
            .map(String::as_str)
            .chain(std::iter::once("id"))
            .filter_map(|column| {
                let sources = if let Some(sources) = merged.get(column) {
                    sources
                } else if preserved.known_columns.iter().any(|known| known == column) {
                    return None;
                } else {
                    conditional.get_or_insert_with(|| {
                        self.using_operand_sources(indices.clone(), preserved, true)
                    })
                };
                Some((column.to_owned(), sources.clone()))
            })
            .collect()
    }

    fn using_operand_sources(
        &self,
        indices: Range<usize>,
        operand: &SqlNaturalJoinPeers,
        requires_catalog: bool,
    ) -> Vec<UsingSource> {
        let shared = Arc::new(UsingOperand {
            relations: operand
                .relations
                .iter()
                .chain(operand.aliased_relations.iter().map(|peer| &peer.relation))
                .cloned()
                .collect(),
            unaliased_count: operand.relations.len(),
            opaque: operand.opaque,
            requires_catalog,
        });
        let mut relation_positions = FxHashMap::default();
        for (position, name) in shared.relations.iter().enumerate() {
            relation_positions.entry(name.as_str()).or_insert(position);
        }
        indices
            .filter_map(|index| {
                let relation = &self.candidates[index].relation;
                let own_relation = relation_positions.get(relation.as_str()).copied();
                (own_relation.is_some() || shared.opaque).then(|| UsingSource {
                    index,
                    operand: Arc::clone(&shared),
                    own_relation,
                })
            })
            .collect()
    }

    pub(super) fn register_using_alias(
        &mut self,
        constraint: &JoinConstraint,
        sources: &UsingSources,
    ) {
        let JoinConstraint::UsingAlias(_, alias) = constraint else {
            return;
        };
        let qualifier = relation_part_key(&ident_key(alias));
        self.scope.bindings.insert(qualifier.clone(), None);
        self.scope
            .using_aliases
            .insert(qualifier, Arc::new(sources.clone()));
    }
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
