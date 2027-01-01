use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::config::v2::schema::NoMistakesConfig;
use anyhow::Result;
pub use no_mistakes_playwright::nextjs_no_caching::{
    extract, extract_program, finish_visitor, low, prepare_visitor, rendering,
    NextjsCachingFinding, NextjsCachingVisitor, RULE_ID,
};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(crate) mod effort;
pub use effort::configure_effort_plan;

mod inputs;
#[doc(hidden)]
pub use inputs::SourceInputs;

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    super::check_indexed_standalone(root, config, check_files)
}

pub(crate) fn diagnostics_with_facts_for_aggregate(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &CheckFactMap,
    inferred_roots: Option<&InferredRoots>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::web().nextjs_caching_diagnostics_aggregate)(
        root,
        config,
        shared,
        inferred_roots,
        defer_suppression,
    )
}

fn check_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    (super::rule_set::web().nextjs_caching_check_files)(root, config, files)
}
