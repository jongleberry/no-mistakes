use super::super::super::catalog::{self, LiveTables, UnresolvedAdd};
use super::super::super::Policy;
use no_mistakes_postgres_sql::dml::GeneratedTableColumns;
use no_mistakes_postgres_sql::idents::{relation_suffix_key, resolve_relation_key};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct CatalogBase {
    pub(in super::super) catalog: GeneratedTableColumns,
    pub(in super::super) trigger: GeneratedTableColumns,
    pub(in super::super) combined: GeneratedTableColumns,
    pub(in super::super) pending_generated: GeneratedTableColumns,
    pub(in super::super) known_tables: BTreeMap<String, bool>,
    pub(in super::super) occupied_views: BTreeSet<String>,
    pub(in super::super) ordered_creations: BTreeMap<String, Vec<String>>,
    pub(in super::super) possibly_dropped: BTreeSet<String>,
    pub(in super::super) pending_sources: BTreeSet<String>,
    pub(in super::super) uncertain_tables: BTreeSet<String>,
    pub(in super::super) uncertain_positions: BTreeMap<String, Vec<usize>>,
    pub(in super::super) guarded_drops: BTreeSet<String>,
    pub(in super::super) known_visible: BTreeMap<String, String>,
    pub(in super::super) ambient_tables: BTreeSet<String>,
    pub(in super::super) unresolved_adds: Vec<UnresolvedAdd>,
}

pub struct Catalogs {
    pub(in super::super) base: Arc<CatalogBase>,
    pub(in super::super) search_path: Option<SqlCreationNamespace>,
}

impl Deref for Catalogs {
    type Target = CatalogBase;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl CatalogBase {
    pub(in super::super) fn build(tables: &LiveTables<'_>, opts: &Policy) -> Arc<Self> {
        let catalog = catalog::catalog_from_tables(tables, &opts.extra_generated_columns);
        let trigger =
            catalog::trigger_catalog_from_tables(tables, &opts.trigger_maintained_columns);
        let mut combined = trigger.clone();
        combined.extend_from(&catalog);
        let pending_generated = catalog::pending_generated_from_tables(tables);
        let known_tables = tables
            .iter()
            .map(|(name, table)| (name.clone(), table.is_complete()))
            .collect();
        let occupied_views = tables.occupied_views.clone();
        let uncertain_tables = tables
            .iter()
            .filter(|(_, table)| table.creation_uncertain)
            .map(|(name, _)| name.clone())
            .collect();
        let known_visible = tables
            .iter()
            .filter(|(name, _)| tables.preferred_by_bare(name))
            .map(|(name, _)| (relation_suffix_key(name).to_owned(), name.clone()))
            .collect();
        let unresolved_adds = tables
            .unresolved_adds
            .iter()
            .filter(|add| {
                add.generated
                    || opts
                        .trigger_maintained_columns
                        .iter()
                        .any(|col| col.eq_ignore_ascii_case(&add.column))
            })
            .cloned()
            .collect();
        Arc::new(Self {
            catalog,
            trigger,
            combined,
            pending_generated,
            known_tables,
            occupied_views,
            ordered_creations: tables
                .iter()
                .filter_map(|(key, table)| {
                    Some((key.clone(), table.identity.ordered_path()?.to_vec()))
                })
                .collect(),
            possibly_dropped: tables
                .iter()
                .filter(|(_, table)| table.possibly_dropped)
                .map(|(key, _)| key.clone())
                .collect(),
            pending_sources: tables
                .pending_sources
                .iter()
                .filter(|pending| pending.start.is_none())
                .map(|pending| pending.source.clone())
                .collect(),
            uncertain_tables,
            uncertain_positions: tables
                .iter()
                .filter_map(|(key, t)| t.uncertain_positions().map(|v| (key.clone(), v)))
                .collect(),
            guarded_drops: tables
                .iter()
                .filter(|(_, table)| table.guarded_drop)
                .map(|(key, _)| key.clone())
                .collect(),
            known_visible,
            ambient_tables: tables
                .iter()
                .filter(|(k, t)| t.identity.ambient() && relation_suffix_key(k) == k.as_str())
                .map(|(k, _)| k.clone())
                .collect(),
            unresolved_adds,
        })
    }
}

impl Catalogs {
    pub(in super::super) fn build(tables: &LiveTables<'_>, opts: &Policy) -> Self {
        Self {
            base: CatalogBase::build(tables, opts),
            search_path: None,
        }
    }

    pub(in super::super) fn known_complete(&self, name: &str) -> bool {
        self.relation_key(name)
            .and_then(|key| self.known_tables.get(&key))
            == Some(&true)
    }

    pub(in super::super) fn pending_move(&self, name: &str) -> bool {
        if self.pending_sources.is_empty() {
            return false;
        }
        if let Some(path) = self.write_search_path(name) {
            if self.pending_on_path(name, path) {
                return true;
            }
        }
        let resolved = self.relation_key(name);
        let key = resolved.as_deref().unwrap_or(name);
        !key.starts_with("pg_temp.")
            && !self.known_tables.contains_key(key)
            && !self.occupied_views.contains(key)
            && (self.pending_sources.contains(key)
                || self.pending_sources.contains(relation_suffix_key(key)))
    }

    pub(in super::super) fn uncertain_creation(&self, name: &str) -> bool {
        if let Some(path) = self.write_search_path(name) {
            let scoped = self.scoped_target(name, path);
            return scoped.as_deref().is_some_and(|key| {
                self.uncertain_tables.contains(key)
                    || (!key.starts_with("pg_temp.")
                        && !self.known_tables.contains_key(key)
                        && !self.occupied_views.contains(key)
                        && self.uncertain_tables.contains(name))
            }) || (matches!(
                path,
                SqlCreationNamespace::Ordered(_) | SqlCreationNamespace::Unresolved
            ) && self.uncertain_tables.contains(name));
        }
        if let Some(key) = self.relation_key(name) {
            return self.uncertain_tables.contains(&key)
                || (!key.starts_with("pg_temp.")
                    && !self.known_tables.contains_key(&key)
                    && self.uncertain_tables.contains(relation_suffix_key(&key)));
        }
        !name.starts_with("pg_temp.")
            && !self.known_tables.contains_key(name)
            && self.uncertain_tables.contains(relation_suffix_key(name))
    }

    pub(in super::super) fn write_search_path(&self, name: &str) -> Option<&SqlCreationNamespace> {
        self.search_path.as_ref().filter(|path| {
            !matches!(path, SqlCreationNamespace::Ambient) && relation_suffix_key(name) == name
        })
    }

    pub(super) fn relation_key(&self, name: &str) -> Option<String> {
        if let Some(path) = self.write_search_path(name) {
            return self.scoped_target(name, path);
        }
        let resolved = resolve_relation_key(self.known_tables.keys().map(String::as_str), name);
        if resolved
            .as_deref()
            .is_some_and(|key| key.starts_with("pg_temp."))
        {
            return resolved;
        }
        self.known_visible.get(name).cloned().or(resolved)
    }
}
