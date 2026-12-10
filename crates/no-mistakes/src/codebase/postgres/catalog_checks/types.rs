use super::uncertainty::ReplayGap;
use no_mistakes_postgres_engine::SchemaCatalog;
use std::{collections::BTreeMap, sync::Arc};

pub(super) type Catalogs = BTreeMap<String, Arc<SchemaCatalog>>;

pub(super) struct Projection {
    pub(super) source: Arc<SchemaCatalog>,
    pub(super) fallback: Option<(Arc<SchemaCatalog>, Evidence)>,
    pub(super) alternate: Option<(Arc<SchemaCatalog>, Evidence)>,
    pub(super) evidence: Evidence,
    pub(super) unresolved: Vec<ReplayGap>,
}

#[derive(Clone, Copy)]
pub(super) struct Evidence {
    pub(super) columns_complete: bool,
    pub(super) partitions_complete: bool,
    pub(super) query_columns_complete: bool,
    pub(super) query_schema_complete: bool,
    pub(super) supplemental_keys_complete: bool,
    pub(super) database_indexes_complete: bool,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Scope {
    pub(super) migrations: Vec<String>,
    pub(super) shape: bool,
    pub(super) path: String,
}
