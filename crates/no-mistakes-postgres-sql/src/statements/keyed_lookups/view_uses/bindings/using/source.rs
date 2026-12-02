use super::Bindings;
use crate::fx::FxHashMap;
use crate::statement_facts::{
    SqlAliasedViewPeer, SqlBareViewRowRead, SqlBareViewRowScope, SqlNaturalJoinPeers,
};
use std::{ops::Range, sync::Arc};

#[derive(Clone)]
pub(in crate::statements::keyed_lookups::view_uses) struct UsingSource {
    pub(in crate::statements::keyed_lookups::view_uses) index: usize,
    pub(super) operand: Arc<UsingOperand>,
    own_relation: Option<usize>,
}

pub(super) struct UsingOperand {
    relations: Vec<String>,
    aliased: Vec<SqlAliasedViewPeer>,
    opaque: bool,
    requires_catalog: bool,
}

impl UsingSource {
    pub(in crate::statements::keyed_lookups::view_uses) fn is_sole(&self) -> bool {
        !self.operand.requires_catalog
            && !self.operand.opaque
            && self.operand.relations.len() + self.operand.aliased.len()
                == usize::from(self.own_relation.is_some())
    }

    pub(super) fn requires_catalog(&self) -> bool {
        self.operand.requires_catalog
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
                    .collect(),
                opaque_peer: self.operand.opaque,
            }],
        }
    }
}

impl Bindings<'_> {
    pub(super) fn using_operand_sources(
        &self,
        indices: Range<usize>,
        operand: &SqlNaturalJoinPeers,
        requires_catalog: bool,
    ) -> Vec<UsingSource> {
        let shared = Arc::new(UsingOperand {
            relations: operand.relations.clone(),
            aliased: operand.aliased_relations.clone(),
            opaque: operand.opaque,
            requires_catalog,
        });
        let mut relation_positions = FxHashMap::default();
        for (position, name) in shared
            .relations
            .iter()
            .chain(shared.aliased.iter().map(|peer| &peer.relation))
            .enumerate()
        {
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
}
