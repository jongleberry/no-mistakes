use super::{Bindings, UsingSources};
use crate::fx::FxHashMap;
use crate::statement_facts::{
    SqlAliasedViewPeer, SqlBareViewRowRead, SqlBareViewRowScope, SqlNaturalJoinPeers,
    SqlViewKeyCondition,
};
use std::{ops::Range, sync::Arc};

#[derive(Clone)]
pub(in crate::statements::keyed_lookups::view_uses) struct UsingSource {
    pub(in crate::statements::keyed_lookups::view_uses) index: usize,
    pub(super) operand: Arc<UsingOperand>,
    own_relation: Option<usize>,
    replaces: Vec<Arc<SqlNaturalJoinPeers>>,
    pub(in crate::statements::keyed_lookups::view_uses) preserves_id_equality: bool,
}

pub(super) struct UsingOperand {
    relations: Vec<String>,
    aliased: Vec<SqlAliasedViewPeer>,
    opaque: bool,
    requires_catalog: bool,
}

impl UsingSource {
    pub(in crate::statements::keyed_lookups::view_uses) fn is_sole(&self) -> bool {
        !self.requires_catalog()
            && !self.operand.opaque
            && self.operand.relations.len() + self.operand.aliased.len()
                == usize::from(self.own_relation.is_some())
    }

    pub(in crate::statements::keyed_lookups::view_uses) fn requires_catalog(&self) -> bool {
        self.operand.requires_catalog || !self.replaces.is_empty()
    }

    pub(in crate::statements::keyed_lookups::view_uses) fn column_presence(
        &self,
        column: &str,
    ) -> Option<SqlViewKeyCondition> {
        let position = self.own_relation.filter(|_| !self.is_sole())?;
        let peer = if let Some(relation) = self.operand.relations.get(position) {
            SqlAliasedViewPeer {
                relation: relation.clone(),
                column_aliases: Vec::new(),
            }
        } else {
            self.operand.aliased[position - self.operand.relations.len()].clone()
        };
        Some(SqlViewKeyCondition::Column {
            peer,
            column: column.to_owned(),
            present: true,
        })
    }

    pub(super) fn replaced_by(&mut self, peers: &Arc<SqlNaturalJoinPeers>) {
        self.replaces.push(Arc::clone(peers));
    }

    pub(in crate::statements::keyed_lookups::view_uses) fn read(
        &self,
        column: &str,
    ) -> SqlBareViewRowRead {
        let peers = self
            .operand
            .relations
            .iter()
            .enumerate()
            .filter(|(index, _)| self.own_relation != Some(*index))
            .map(|(_, relation)| relation.clone())
            .chain(
                self.replaces
                    .iter()
                    .flat_map(|peer| peer.relations.iter().cloned()),
            )
            .collect();
        SqlBareViewRowRead {
            name: column.to_owned(),
            scopes: vec![SqlBareViewRowScope {
                view_input: true,
                known_peer_column: false,
                peers,
                aliased_peers: self
                    .operand
                    .aliased
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| {
                        self.own_relation != Some(self.operand.relations.len() + index)
                    })
                    .map(|(_, peer)| peer.clone())
                    .chain(
                        self.replaces
                            .iter()
                            .flat_map(|peer| peer.aliased_relations.iter().cloned()),
                    )
                    .collect(),
                opaque_peer: self.operand.opaque || self.replaces.iter().any(|peer| peer.opaque),
                system_column_peers: Vec::new(),
            }],
        }
    }
}

impl Bindings<'_> {
    pub(super) fn using_operand_sources(
        &self,
        indices: Range<usize>,
        operand: &super::super::natural::JoinColumns,
        requires_catalog: bool,
    ) -> Vec<UsingSource> {
        let shared = Arc::new(UsingOperand {
            relations: operand.peers.relations.clone(),
            aliased: operand.peers.aliased_relations.clone(),
            opaque: operand.peers.opaque,
            requires_catalog,
        });
        let mut relation_positions = FxHashMap::default();
        for (position, site) in operand
            .relation_sites
            .iter()
            .chain(&operand.aliased_sites)
            .enumerate()
        {
            relation_positions.insert(*site, position);
        }
        indices
            .filter_map(|index| {
                let candidate = &self.candidates[index];
                let own_relation = relation_positions
                    .get(&(candidate.line, candidate.column))
                    .copied();
                (own_relation.is_some() || shared.opaque).then(|| UsingSource {
                    index,
                    operand: Arc::clone(&shared),
                    own_relation,
                    replaces: Vec::new(),
                    preserves_id_equality: true,
                })
            })
            .collect()
    }
}

pub(in super::super) fn keep_unmerged_left(
    left: &mut UsingSources,
    output: &mut UsingSources,
    right: &SqlNaturalJoinPeers,
) {
    let replacement =
        (!right.relations.is_empty() || !right.aliased_relations.is_empty() || right.opaque)
            .then(|| Arc::new(right.clone()));
    left.retain(|column, sources| {
        if right.known_columns.contains(column)
            || right
                .aliased_relations
                .iter()
                .any(|peer| peer.column_aliases.contains(column))
        {
            return false;
        }
        if let Some(replacement) = &replacement {
            for source in sources.iter_mut() {
                source.replaced_by(replacement);
            }
        }
        if let Some(right) = output.get_mut(column) {
            right.append(sources);
            return false;
        }
        true
    });
}
