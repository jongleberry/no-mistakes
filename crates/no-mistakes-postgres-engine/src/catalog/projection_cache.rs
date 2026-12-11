use super::{view_definition::ViewProjections, SchemaCatalog};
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

impl SchemaCatalog {
    pub(super) fn projections(&self) -> &ProjectionCache {
        self.projections.get_or_init(Default::default)
    }
}
