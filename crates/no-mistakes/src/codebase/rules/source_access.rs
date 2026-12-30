use crate::codebase::ts_source::{FileInventory, SourceStore};
use std::path::PathBuf;
use std::sync::Arc;

pub fn source_store_for_files(files: &[PathBuf]) -> Arc<SourceStore> {
    Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(files))))
}

pub fn complete_source_store_for_files(files: &[PathBuf]) -> Arc<SourceStore> {
    Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(files))).with_complete_inventory())
}

pub use no_mistakes_rule_kernel::source_access::{
    checked_source, read_failure, read_language_source,
};
pub(crate) use no_mistakes_rule_kernel::source_access::{invalid_utf8, unanalyzable_source};

#[doc(hidden)]
pub fn read_selected_source(
    root: &std::path::Path,
    path: &std::path::Path,
    rule_id: &str,
    sources: &SourceStore,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> std::result::Result<Arc<str>, Box<super::RuleFinding>> {
    sources.read_source_path(path).map_err(|error| {
        if let Some(session) = session {
            session.record_check_file_analysis_gap(rule_id, path);
        }
        Box::new(read_failure(root, path, rule_id, &error))
    })
}

#[doc(hidden)]
pub fn collect_parallel_diagnostics(
    config: &crate::config::v2::NoMistakesConfig,
    rule_id: &str,
    run: impl Fn(
            &crate::config::v2::schema::RuleDef,
        )
            -> anyhow::Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics>
        + Sync
        + Send,
) -> anyhow::Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    use rayon::prelude::*;
    let outputs: anyhow::Result<Vec<_>> = config
        .rule_applications(rule_id)
        .into_par_iter()
        .map(run)
        .collect();
    let mut diagnostics = no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics::default();
    for output in outputs? {
        diagnostics.append(output);
    }
    Ok(super::file_diagnostics::sorted(diagnostics))
}

pub(crate) fn suppress_invalid_utf8(
    findings: &mut Vec<super::RuleFinding>,
    error: &std::io::Error,
) {
    if let Some(error) = invalid_utf8(error) {
        super::suppress_rule_findings_with_source(
            findings,
            &String::from_utf8_lossy(error.as_bytes()),
        );
    }
}
