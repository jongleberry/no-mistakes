use super::{
    view_definition::{PreparedView, ViewProjections},
    SchemaCatalog,
};
use no_mistakes_postgres_sql::usage::SqlCatalogUsage;
use sqlparser::ast::Query;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

pub(super) struct RecoveredQuery {
    pub query: Box<Query>,
    pub usage: SqlCatalogUsage,
}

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

impl SchemaCatalog {
    pub(super) fn projections(&self) -> &ProjectionCache {
        self.projections.get_or_init(Default::default)
    }

    pub(super) fn cache_recovered_view_queries(
        &self,
        mut queries: BTreeMap<String, RecoveredQuery>,
    ) {
        if queries.is_empty() {
            return;
        }
        let cache = self
            .projections()
            .view_projections
            .get_or_init(Default::default);
        for view in self.views.values() {
            if let Some(recovered) = queries.remove(&view.name) {
                let mut prepared = PreparedView::new(view, Some(recovered.query.into()));
                prepared.recovered_usage = Some(Arc::new(recovered.usage));
                cache.insert(view.name.clone(), prepared);
            }
        }
    }
}
