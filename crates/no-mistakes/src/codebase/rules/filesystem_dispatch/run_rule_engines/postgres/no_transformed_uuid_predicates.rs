use super::super::super::{postgres_no_transformed_uuid_predicates, Result, RuleFinding};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn run(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    match facts {
        Some(facts) => postgres_no_transformed_uuid_predicates::check_with_files_sources_and_facts(
            root, config, files, sources, facts,
        ),
        None => postgres_no_transformed_uuid_predicates::check_with_files_and_sources(
            root, config, files, sources,
        ),
    }
}
