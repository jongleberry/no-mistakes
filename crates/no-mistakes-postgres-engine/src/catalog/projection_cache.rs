use super::{
    view_definition::{PreparedView, ViewProjections},
    SchemaCatalog,
};
use no_mistakes_postgres_sql::usage::SqlCatalogUsage;
use sqlparser::ast::Query;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

#[derive(Debug, Default)]
pub(super) struct ProjectionCache {
    pub(super) trigger_body_kinds:
        OnceLock<Result<super::trigger_body_kinds::TriggerBodyKinds, String>>,
    pub(super) trigger_writes: OnceLock<Result<Vec<super::CatalogTriggerWrites>, String>>,
    pub(super) discriminant_functions: OnceLock<BTreeMap<String, super::discriminant::Guard>>,
    pub(super) count_owners: OnceLock<super::count_owners::CatalogCountOwnerAnalysis>,
    pub(super) scalar_function_names: OnceLock<Arc<BTreeSet<Vec<String>>>>,
    pub(super) enum_index: OnceLock<super::enums::EnumIndex>,
    pub(super) view_projections: OnceLock<ViewProjections>,
}

pub(super) struct RecoveredView {
    pub query: Box<Query>,
    pub reads: SqlCatalogUsage,
    pub count_owner_safe: bool,
}

impl SchemaCatalog {
    /// Direct reads of the qualified query already checked during recovery.
    pub fn recovered_view_reads(&self, name: &str) -> Option<Arc<SqlCatalogUsage>> {
        let cache = self.projections().view_projections.get()?;
        cache.get(name)?.recovered_reads.clone()
    }

    pub(super) fn projections(&self) -> &ProjectionCache {
        self.projections.get_or_init(Default::default)
    }

    pub(super) fn cache_recovered_view_queries(
        &self,
        mut queries: BTreeMap<String, RecoveredView>,
    ) {
        if queries.is_empty() {
            return;
        }
        let cache = self
            .projections()
            .view_projections
            .get_or_init(Default::default);
        for view in self.views.values() {
            if let Some(query) = queries.remove(&view.name) {
                cache.insert(view.name.clone(), PreparedView::new(view, Some(query)));
            }
        }
    }
}
