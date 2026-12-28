use crate::codebase::rules::test_no_dependency_pins::*;
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_source::SourceStore;
use std::path::{Path, PathBuf};

fn source_store_for_files(files: &[PathBuf]) -> std::sync::Arc<SourceStore> {
    crate::codebase::rules::source_store_for_files(files)
}

fn suppress_rule_findings_with_sources(
    root: &Path,
    findings: &mut Vec<RuleFinding>,
    sources: &SourceStore,
) {
    crate::test_support::registered::suppress(root, findings, sources);
}

mod tests;
