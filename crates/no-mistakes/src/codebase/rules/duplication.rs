use super::complexity::{is_ts_source, ComplexityDemand};
use super::path_filter::RulePathFilter;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod bash_tokens;
mod generated;
mod languages;
#[doc(hidden)]
pub mod prepare;
mod python_tokens;
mod rust_tokens;
#[doc(hidden)]
pub mod suppression;
mod tree_sitter_parser;
mod tree_sitter_tokens;
#[doc(hidden)]
pub use languages::DuplicationLanguage;
pub(crate) use generated::generated as is_generated_source;
pub(crate) use tree_sitter_tokens::collect_tree_sitter_tokens;

pub const RULE_ID: &str = "duplication";

#[doc(hidden)]
pub fn add_demands(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    demands: &mut BTreeMap<PathBuf, ComplexityDemand>,
) -> Result<()> {
    for rule in config.rule_applications(RULE_ID) {
        let filter = RulePathFilter::new(root, config, rule)?;
        for file in files
            .iter()
            .filter(|path| is_ts_source(path) && filter.is_match(path))
        {
            demands.entry(normalize_path(file)).or_default().duplication = true;
        }
    }
    Ok(())
}

super::quality_metrics::registered_metrics_rule_entrypoints!(duplication_diagnostics_prepared);

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
