//! Delegating facade and fact-scope selection for `production-dependency-declarations`.

pub(crate) mod inputs;

use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
};
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_resolver::{normalize_path, ScopedImportResolver};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "production-dependency-declarations";

#[doc(hidden)]
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub workspace_roots: Vec<String>,
    pub allowed_fields: Vec<String>,
    pub test_file_patterns: Vec<String>,
}

#[doc(hidden)]
pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
    let paths = required_import_fact_files(root, config, all_files)?;
    let facts = collect_check_facts_with_graph_files_playwright_sources_and_session(
        &session,
        root,
        (all_files.to_vec(), Vec::new()),
        CheckFactPlan {
            graph: import_fact_plan(),
            production_import_paths: paths,
            ..Default::default()
        },
        None,
        std::sync::Arc::clone(&sources),
    );
    super::nextjs_redirect_destinations::with_standalone_resolver(
        root,
        config,
        all_files,
        &sources,
        |resolver| {
            check_with_files_sources_and_facts(
                root,
                config,
                all_files,
                &sources,
                Some(&facts),
                resolver.project_imports(),
            )
        },
    )
}

/// Explicit union-fact demand; metadata and unsupported source extensions are
/// retained because the historical rule parsed every in-scope visible path.
#[doc(hidden)]
pub fn required_import_fact_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<std::sync::Arc<std::collections::BTreeSet<PathBuf>>> {
    let skip = super::skip_dir_set(config);
    let mut paths = std::collections::BTreeSet::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        if let Ok(roots) = workspace_roots(root, &opts) {
            paths.extend(
                all_files
                    .iter()
                    .filter(|path| super::file_allowed_by_roots_and_skip(root, &skip, path, &roots))
                    .map(|path| normalize_path(path)),
            );
        }
    }
    Ok(std::sync::Arc::new(paths))
}

#[doc(hidden)]
pub fn import_fact_plan() -> crate::codebase::ts_source::facts::TsFactPlan {
    crate::codebase::ts_source::facts::TsFactPlan {
        imports: true,
        ..Default::default()
    }
}

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: Option<&dyn TsFactLookup>,
    resolver: &ScopedImportResolver<'_>,
) -> Result<Vec<RuleFinding>> {
    (super::rule_set::graph_policy().policy.production_dep_check)(
        root, config, all_files, sources, facts, resolver,
    )
}

#[doc(hidden)]
pub fn workspace_roots(root: &Path, opts: &Options) -> Result<Vec<PathBuf>, String> {
    if opts.workspace_roots.is_empty() {
        return Err(
            "workspaceRoots is required and must list at least one workspace root; it is not \
             inferred from the check root"
                .to_string(),
        );
    }
    Ok(opts
        .workspace_roots
        .iter()
        .map(|relative| normalize_path(&crate::config::resolve(root, Path::new(relative))))
        .collect())
}
