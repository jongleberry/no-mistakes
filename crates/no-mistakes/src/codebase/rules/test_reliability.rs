use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_testing_engine::ids::{PLAYWRIGHT_NO_SERIAL, TEST_NO_RETRIES};
pub(crate) use no_mistakes_testing_engine::test_reliability::{options, SourceDemand};
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub mod scope;
pub use scope::required_files;

pub(crate) fn configured(config: &NoMistakesConfig) -> bool {
    super::rule_enabled(config, TEST_NO_RETRIES)
        || super::rule_enabled(config, PLAYWRIGHT_NO_SERIAL)
}

#[doc(hidden)]
pub struct Inputs<'a> {
    pub root: &'a Path,
    pub snapshot: &'a crate::codebase::ts_source::VisiblePathSnapshot,
    pub files: &'a [PathBuf],
    pub sources: &'a SourceStore,
    pub facts: Option<&'a CheckFactMap>,
    pub session: Option<&'a AnalysisSession>,
}

pub(crate) fn check_prepared(
    rule_id: &str,
    config: &NoMistakesConfig,
    inputs: Inputs<'_>,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(rule_id, config, inputs, true).map(|diagnostics| diagnostics.findings)
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    rule_id: &str,
    config: &NoMistakesConfig,
    inputs: Inputs<'_>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::testing()
        .test_reliability
        .diagnostics_prepared)(rule_id, config, &inputs, defer_suppression)
}
