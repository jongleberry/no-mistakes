use super::{
    missing_tracked_inventory,
    options::Options,
    scan::{scan_diagnostics, ScanContext},
};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub trait Scope {
    fn inventory(&self, root: &Path) -> Option<Arc<Vec<PathBuf>>>;
    fn visible(&self, root: &Path) -> Arc<Vec<PathBuf>>;
    fn allowed(&self, path: &Path) -> bool;
    fn filter(&self, files: &[PathBuf]) -> Result<Vec<PathBuf>>;
}

pub fn scan<
    S: no_mistakes_ts_analysis::source_access::SourceAccess
        + no_mistakes_rule_kernel::suppression::SuppressionSources,
>(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    target_roots: &[PathBuf],
    context: &ScanContext<'_, S>,
    scope: &impl Scope,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for target_root in target_roots {
        // A non-Git umbrella's fallback list must never prove membership
        // in its nested project's Git index.
        let inventory = scope
            .inventory(target_root)
            .ok_or_else(|| missing_tracked_inventory(target_root))?;
        let tracked = inventory
            .iter()
            .filter(|path| path.starts_with(target_root) && scope.allowed(path))
            .cloned()
            .collect::<Vec<_>>();
        let tracked = scope.filter(&tracked)?;
        let mut target_files = files.to_vec();
        target_files.extend(
            scope
                .visible(target_root)
                .iter()
                .filter(|path| scope.allowed(path))
                .cloned(),
        );
        target_files.sort();
        target_files.dedup();
        let target_files = scope.filter(&target_files)?;
        // Supplemental scoped configs still read through the one request
        // store, retaining shared success/failure identity.
        diagnostics.append(scan_diagnostics(
            root,
            opts,
            &target_files,
            &tracked,
            std::slice::from_ref(target_root),
            context,
        ));
    }
    Ok(diagnostics)
}
