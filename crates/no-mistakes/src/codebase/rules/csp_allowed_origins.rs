use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod options;

pub use no_mistakes_rules_quality::csp_allowed_origins::RULE_ID;
use no_mistakes_rules_quality::csp_allowed_origins::{
    check_application, collect, origins_from_payload, CspFacts, FileFacts, ParsedOrigin,
};
use options::applications;
pub(super) use options::validate_options;

pub(crate) fn collect_for_plan_opaque(
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    plan: &CheckFactPlan,
) -> Option<Box<dyn std::any::Any + Send + Sync>> {
    plan.csp_allowed_origins_paths
        .contains(path)
        .then(|| Box::new(collect(program, source, path)) as Box<dyn std::any::Any + Send + Sync>)
}

struct PreparedFacts<'a>(Option<&'a CheckFactMap>);

impl CspFacts for PreparedFacts<'_> {
    fn get(&self, path: &Path) -> Option<FileFacts<'_>> {
        let facts = self.0?.ts.get(path)?;
        Some(FileFacts {
            parse_error: facts.parse_error.as_deref(),
            origins: origins_from_payload(facts.csp_allowed_origins.as_deref()),
        })
    }

    fn is_indexable(&self, path: &Path) -> bool {
        crate::codebase::dependencies::extract::is_indexable(path)
    }
}

#[doc(hidden)]
pub fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Arc<BTreeSet<PathBuf>>> {
    let mut paths = BTreeSet::new();
    for app in applications(root, config, files)? {
        for csp_file in app.csp_files {
            if crate::codebase::dependencies::extract::is_indexable(&csp_file) {
                paths.insert(csp_file);
            }
        }
        paths.extend(app.target_files);
    }
    Ok(Arc::new(paths))
}

/// Check configured JS/TS/JSX/TSX files for third-party browser origins missing from CSP.
pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files(root, config, files).map(|diagnostics| diagnostics.findings)
}

#[doc(hidden)]
pub fn diagnostics_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<AnalysisDiagnostics> {
    let paths = required_files(root, config, files)?;
    let sources = super::source_store_for_files(files);
    let target_paths: Vec<PathBuf> = paths.iter().cloned().collect();
    let plan = CheckFactPlan {
        csp_allowed_origins_paths: paths,
        ..Default::default()
    };
    let facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            target_paths,
            Vec::new(),
            plan,
            None,
            Arc::clone(&sources),
        );
    diagnostics_prepared(root, config, files, Some(&facts), &sources, None, false)
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(root, config, files, facts, sources, session, true)
        .map(|diagnostics| diagnostics.findings)
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let normalized_root = normalize_path(root);
    let apps = applications(&normalized_root, config, files)?;
    super::file_diagnostics::collect_prepared_applications(
        RULE_ID,
        &normalized_root,
        apps,
        sources,
        session,
        defer_suppression,
        |app| check_application(&normalized_root, app, &PreparedFacts(facts), sources),
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
