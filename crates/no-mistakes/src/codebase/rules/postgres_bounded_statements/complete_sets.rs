use super::RULE_ID;
use crate::codebase::postgres::statements::{SqlBoundItemKind, SqlBoundQuery};
use crate::codebase::postgres::{SchemaCatalog, SqlBoundFact, SqlBoundKind};
use anyhow::{bail, Result};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct CompleteSets(BTreeMap<String, String>);

impl CompleteSets {
    pub(super) fn compile(
        configured: &BTreeMap<String, String>,
        catalog: &SchemaCatalog,
    ) -> Result<Self> {
        let mut resolved = BTreeMap::new();
        for (relation, parent) in configured {
            let Some(table) = catalog.bounded_relation(relation) else {
                bail!("{RULE_ID} option completeSetWrites: {relation} does not resolve to a catalog table");
            };
            let indexed = table.indexes.iter().any(|index| {
                index.valid
                    && index.ready
                    && index.live
                    && index.access_method.eq_ignore_ascii_case("btree")
                    && index.predicate.is_none()
                    && index.keys.first().is_some_and(|key| {
                        key.ordering_supported && key.column.as_ref() == Some(parent)
                    })
            });
            if !indexed {
                bail!("{RULE_ID} option completeSetWrites: {relation}.{parent} must lead a usable non-partial B-tree index");
            }
            if resolved
                .insert(table.name.clone(), parent.clone())
                .is_some()
            {
                bail!("{RULE_ID} option completeSetWrites: {relation} resolves to a duplicate catalog table");
            }
        }
        Ok(Self(resolved))
    }

    pub(super) fn target<'a>(
        &self,
        fact: &SqlBoundFact,
        query: &SqlBoundQuery,
        catalog: &'a SchemaCatalog,
    ) -> Option<(&'a str, usize, usize)> {
        if self.0.is_empty() || !matches!(fact.kind, SqlBoundKind::Update | SqlBoundKind::Delete) {
            return None;
        }
        let item = query.items.get(fact.target?)?;
        let SqlBoundItemKind::Table(name) = &item.kind else {
            return None;
        };
        let table = catalog.bounded_relation(name)?;
        let parent = self.0.get(&table.name)?;
        let pins_parent = item
            .pins
            .iter()
            .any(|pin| &pin.column == parent && pin.single_value && pin.alternative.is_none());
        pins_parent.then_some((table.name.as_str(), item.line, item.column))
    }
}
