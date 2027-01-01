use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "required-local-docs";
pub const REQUIRED_DOC_SECTION_RULE_ID: &str = "required-doc-section";

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(Vec::new());
    }
    (super::rule_set::quality().docs.required_local_docs_check)(root, config)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(Vec::new());
    }
    (super::rule_set::quality()
        .docs
        .required_local_docs_check_with_files)(root, config, all_files)
}

pub fn check_required_doc_section(
    root: &Path,
    config: &NoMistakesConfig,
) -> Result<Vec<RuleFinding>> {
    if config
        .rule_applications(REQUIRED_DOC_SECTION_RULE_ID)
        .is_empty()
    {
        return Ok(Vec::new());
    }
    (super::rule_set::quality().docs.required_doc_section_check)(root, config)
}

pub(crate) fn check_required_doc_section_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    diagnostics_with_files_and_sources(root, config, all_files, &sources, true)
        .map(|output| output.findings)
}

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    if config
        .rule_applications(REQUIRED_DOC_SECTION_RULE_ID)
        .is_empty()
    {
        return Ok(AnalysisDiagnostics::default());
    }
    (super::rule_set::quality()
        .docs
        .required_doc_section_diagnostics)(root, config, all_files, sources, defer_suppression)
}
