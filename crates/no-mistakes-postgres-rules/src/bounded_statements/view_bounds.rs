//! An explicit, request-scoped cardinality contract for catalog views.
use super::RULE_ID;
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{CatalogView, SchemaCatalog};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ViewBoundMode {
    Bounded,
    Unbounded,
}

#[derive(Default)]
pub struct ViewBounds {
    /// Report a table the catalog does not know, to ask what a catalog would let the rule judge.
    pub assume_tables: bool,
    views: BTreeMap<String, ViewBoundMode>,
    pub keys: super::column_bounds::ColumnBounds,
    pub complete_sets: super::complete_sets::CompleteSets,
    pub domain_rows: Option<u64>,
}

impl ViewBounds {
    pub fn compile(
        configured: &BTreeMap<String, ViewBoundMode>,
        catalog: &SchemaCatalog,
    ) -> Result<Self> {
        let mut resolved = BTreeMap::new();
        for (name, mode) in configured {
            let Some(view) = catalog.bounded_view_relation(name) else {
                if catalog.is_migration_only() && catalog.resolves_to_skipped_view(name) {
                    continue;
                }
                bail!("{RULE_ID} option viewBounds: {name} does not resolve to one catalog view");
            };
            if resolved.insert(view.name.clone(), *mode).is_some() {
                bail!("{RULE_ID} option viewBounds: {name} resolves to a duplicate catalog view");
            }
        }
        Ok(Self {
            views: resolved,
            keys: Default::default(),
            domain_rows: None,
            complete_sets: Default::default(),
            assume_tables: false,
        })
    }

    /// Bounds with no configuration that treat every named table as one that exists.
    pub fn assuming_tables(domain_rows: Option<u64>) -> Self {
        Self {
            assume_tables: true,
            domain_rows,
            ..Self::default()
        }
    }

    pub fn get<'a>(
        &self,
        name: &str,
        catalog: &'a SchemaCatalog,
    ) -> Option<(&'a CatalogView, ViewBoundMode)> {
        if self.views.is_empty() {
            return None;
        }
        let view = catalog.bounded_view_relation(name)?;
        let mode = self.views.get(&view.name)?;
        Some((view, *mode))
    }
}
