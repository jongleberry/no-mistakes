//! Shared facade helpers for graph-backed React rules registered in `WebRules`.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactMap, CheckFactPlan,
};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) type DiagnosticsFn = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    (Option<&CheckFactMap>, Option<&DepGraph>),
    &SourceStore,
    Option<&AnalysisSession>,
    bool,
) -> Result<AnalysisDiagnostics>;

pub(super) fn graph_plan(config: &NoMistakesConfig, rule_id: &str) -> Option<GraphBuildPlan> {
    config.rule_configured(rule_id).then(|| GraphBuildPlan {
        imports: true,
        ..Default::default()
    })
}

pub(super) fn required_indexable_files(
    config: &NoMistakesConfig,
    rule_id: &str,
    files: &[PathBuf],
) -> Result<Arc<BTreeSet<PathBuf>>> {
    if config
        .rule_applications(rule_id)
        .into_iter()
        .next()
        .is_none()
    {
        return Ok(Arc::default());
    }
    Ok(Arc::new(
        files
            .iter()
            .filter(|path| is_indexable(path))
            .cloned()
            .collect(),
    ))
}

pub(super) fn check_with_plan(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    paths: Arc<BTreeSet<PathBuf>>,
    plan: CheckFactPlan,
    diagnostics: DiagnosticsFn,
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(files);
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        root,
        paths.iter().cloned().collect(),
        Vec::new(),
        plan,
        None,
        Arc::clone(&sources),
    );
    Ok(diagnostics(
        root,
        config,
        files,
        (Some(&facts), None),
        &sources,
        None,
        false,
    )?
    .findings)
}

pub(super) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    diagnostics: DiagnosticsFn,
) -> Result<Vec<RuleFinding>> {
    Ok(diagnostics(root, config, files, (facts, None), sources, session, true)?.findings)
}

macro_rules! react_rule_facade {
    (
        rule_id: $rule_id:literal,
        paths_field: $paths_field:ident,
        collect_hook: $collect_hook:ident,
        diagnostics_hook: $diagnostics_hook:ident,
        check_doc: $check_doc:literal,
        graph_doc: $graph_doc:literal,
        required_doc: $required_doc:literal $(,)?
    ) => {
        pub const RULE_ID: &str = $rule_id;

        #[doc = $graph_doc]
        pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
            facade::graph_plan(config, RULE_ID)
        }

        #[doc = $required_doc]
        #[doc(hidden)]
        pub fn required_files(
            config: &NoMistakesConfig,
            files: &[PathBuf],
        ) -> Result<Arc<BTreeSet<PathBuf>>> {
            facade::required_indexable_files(config, RULE_ID, files)
        }

        pub(crate) fn collect_program_opaque(
            source: &str,
            program: &oxc_ast::ast::Program<'_>,
            semantic: Option<&oxc_semantic::Semantic<'_>>,
        ) -> Box<dyn std::any::Any + Send + Sync> {
            (super::rule_set::web().$collect_hook)(source, program, semantic)
        }

        #[doc = $check_doc]
        pub fn check_with_files(
            root: &Path,
            config: &NoMistakesConfig,
            files: &[PathBuf],
        ) -> Result<Vec<RuleFinding>> {
            let paths = required_files(config, files)?;
            let plan = CheckFactPlan {
                $paths_field: Arc::clone(&paths),
                ..Default::default()
            };
            facade::check_with_plan(root, config, files, paths, plan, diagnostics_with_graph)
        }

        pub(crate) fn check_prepared(
            root: &Path,
            config: &NoMistakesConfig,
            files: &[PathBuf],
            facts: Option<&CheckFactMap>,
            sources: &SourceStore,
            session: Option<&AnalysisSession>,
        ) -> Result<Vec<RuleFinding>> {
            facade::check_prepared(
                root,
                config,
                files,
                facts,
                sources,
                session,
                diagnostics_with_graph,
            )
        }

        /// Entry point of the aggregate check, which holds the canonical graph.
        #[doc(hidden)]
        pub fn diagnostics_with_graph(
            root: &Path,
            config: &NoMistakesConfig,
            files: &[PathBuf],
            facts_and_graph: (Option<&CheckFactMap>, Option<&DepGraph>),
            sources: &SourceStore,
            session: Option<&AnalysisSession>,
            defer_suppression: bool,
        ) -> Result<AnalysisDiagnostics> {
            (super::rule_set::web().$diagnostics_hook)(
                root,
                config,
                files,
                facts_and_graph,
                sources,
                session,
                defer_suppression,
            )
        }
    };
}

pub(super) use react_rule_facade;
