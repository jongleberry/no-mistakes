use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::csp_allowed_origins::RULE_ID;
use no_mistakes_core::codebase::rules::file_diagnostics::collect_prepared_applications;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_quality::csp_allowed_origins::{
    check_application, collect, origins_from_payload, CspFacts, FileFacts, ParsedOrigin,
};
use std::any::Any;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) mod options;
use options::applications;

pub(crate) fn collect_for_plan(
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
) -> Box<dyn Any + Send + Sync> {
    Box::new(collect(program, source, path))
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
        no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
    }
}

pub(crate) fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Arc<BTreeSet<PathBuf>>> {
    let mut paths = BTreeSet::new();
    for app in applications(root, config, files)? {
        for csp_file in app.csp_files {
            if no_mistakes_core::codebase::dependencies::extract::is_indexable(&csp_file) {
                paths.insert(csp_file);
            }
        }
        paths.extend(app.target_files);
    }
    Ok(Arc::new(paths))
}

pub(crate) fn diagnostics_prepared(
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
    collect_prepared_applications(
        RULE_ID,
        &normalized_root,
        apps,
        sources,
        session,
        defer_suppression,
        |app| check_application(&normalized_root, app, &PreparedFacts(facts), sources),
    )
}
