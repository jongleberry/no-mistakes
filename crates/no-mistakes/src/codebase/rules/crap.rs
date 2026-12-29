use super::complexity::ComplexityDemand;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "crap";

pub(super) fn add_demands(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    session: Option<&AnalysisSession>,
    demands: &mut BTreeMap<PathBuf, ComplexityDemand>,
) -> Result<()> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(());
    }
    (super::rule_set::quality().metrics.add_crap_demands)(root, config, files, session, demands)
}

super::quality_metrics::registered_metrics_rule_entrypoints!(crap_diagnostics_prepared);
