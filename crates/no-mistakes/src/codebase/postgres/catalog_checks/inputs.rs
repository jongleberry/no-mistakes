use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{
    schema::{CatalogConflictTreatment, CatalogConflicts},
    NoMistakesConfig,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

#[derive(Default)]
pub struct CatalogCheckRequest<'a> {
    pub connection_env: Option<&'a str>,
    pub conflicts: Option<CatalogConflicts>,
    pub treatment: Option<CatalogConflictTreatment>,
}

pub struct CatalogCheckInputs<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub facts: &'a CheckFactMap,
    pub files: &'a [std::path::PathBuf],
    pub sources: &'a SourceStore,
    pub request: CatalogCheckRequest<'a>,
}

pub struct CatalogCheckProjection {
    pub config: NoMistakesConfig,
    pub facts: CheckFactMap,
    pub alternate: Option<(NoMistakesConfig, CheckFactMap)>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub unresolved: Vec<RuleFinding>,
}

impl CatalogCheckRequest<'_> {
    /// No live catalog, no allowance to audit, and no rule that reads a catalog.
    pub(super) fn asks_for_nothing(&self, config: &NoMistakesConfig) -> bool {
        self.connection_env.is_none()
            && config.postgres_catalog.allow.is_empty()
            && super::applications(config).next().is_none()
    }
}
