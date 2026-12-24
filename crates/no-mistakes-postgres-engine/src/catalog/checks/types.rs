use super::uncertainty::ReplayGap;
use crate::SchemaCatalog;
use serde::Deserialize;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ConflictSeverity {
    #[default]
    Warn,
    Error,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ConflictTreatment {
    Skip,
    Both,
    #[default]
    Sql,
    Database,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ConflictAllowance {
    pub object: String,
    pub reason: String,
}

pub struct Projection {
    pub source: Arc<SchemaCatalog>,
    pub fallback: Option<(Arc<SchemaCatalog>, Evidence)>,
    pub alternate: Option<(Arc<SchemaCatalog>, Evidence)>,
    pub evidence: Evidence,
    pub unresolved: Vec<ReplayGap>,
}

#[derive(Clone, Copy)]
pub struct Evidence {
    pub columns_complete: bool,
    pub partitions_complete: bool,
    pub query_columns_complete: bool,
    pub query_schema_complete: bool,
    pub supplemental_keys_complete: bool,
    pub database_indexes_complete: bool,
}

#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Scope {
    pub migrations: Vec<String>,
    /// Project folders that `migrations` has to escape, as the config spells them.
    pub escaped_roots: Vec<String>,
    pub shape: bool,
    pub path: String,
}

impl Scope {
    /// `migrations` for a message.
    pub(super) fn authored_migrations(&self) -> Vec<String> {
        self.migrations
            .iter()
            .map(|glob| no_mistakes_rule_kernel::paths::authored_glob(&self.escaped_roots, glob))
            .collect()
    }
}
