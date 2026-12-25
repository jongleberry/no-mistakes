//! Checks native HTML controls nested in JSX, directly or through components.
pub(crate) mod extract;
mod link;
mod report;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use crate::config::v2::Unanalyzable;
use anyhow::Result;
use link::Link;
use report::check_file;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const RULE_ID: &str = "react-no-nested-buttons-and-links";

/// Imports resolve through the canonical graph, to follow shared components.
pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    config.rule_configured(RULE_ID).then(|| GraphBuildPlan {
        imports: true,
        ..Default::default()
    })
}

fn selected_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<PathBuf>> {
    super::selected_rule_files_matching_with_sources(root, config, rule, files, sources, |path| {
        matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("jsx" | "tsx")
        )
    })
}

/// Every script file: a selected file may use a component defined outside it.
#[doc(hidden)]
pub fn required_files(
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Arc<BTreeSet<PathBuf>>> {
    if config.rule_applications(RULE_ID).into_iter().next().is_none() {
        return Ok(Arc::default());
    }
    Ok(Arc::new(
        files
            .iter()
            .filter(|path| crate::codebase::dependencies::extract::is_indexable(path))
            .cloned()
            .collect(),
    ))
}

pub(crate) fn collect_program_opaque(
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    semantic: Option<&oxc_semantic::Semantic<'_>>,
) -> Box<dyn std::any::Any + Send + Sync> {
    Box::new(extract::collect(source, program, semantic))
}

/// Check scoped JSX and TSX files for native buttons and links nested in one another.
pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(files);
    let plan = CheckFactPlan {
        nested_control_paths: required_files(config, files)?,
        ..Default::default()
    };
    let facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            plan.nested_control_paths.iter().cloned().collect(),
            Vec::new(),
            plan,
            None,
            Arc::clone(&sources),
        );
    Ok(diagnostics_prepared(root, config, files, (Some(&facts), None), &sources, None, false)?
        .findings)
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    let diagnostics =
        diagnostics_prepared(root, config, files, (facts, None), sources, session, true)?;
    Ok(diagnostics.findings)
}

fn resolve_unanalyzable(config: &NoMistakesConfig, rule: &RuleDef) -> Result<Unanalyzable> {
    let resolved = config.effective_rule_analysis(rule)?.unanalyzable;
    if rule.options.get("unanalyzable").is_some() || config.unanalyzable.is_some() {
        Ok(resolved)
    } else {
        Ok(Unanalyzable::Advise)
    }
}

/// Entry point of the aggregate check, which holds the canonical graph.
#[doc(hidden)]
pub fn diagnostics_with_graph(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    (facts, graph): (Option<&CheckFactMap>, Option<&DepGraph>),
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    diagnostics_prepared(
        root,
        config,
        files,
        (facts, graph),
        sources,
        session,
        defer_suppression,
    )
}

fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    (facts, graph): (Option<&CheckFactMap>, Option<&DepGraph>),
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut runs = Vec::new();
    let mut all_selected = crate::fx::FxHashSet::default();
    for rule in config.rule_applications(RULE_ID) {
        let policy = resolve_unanalyzable(config, rule)?;
        let selected = selected_files(root, config, rule, files, sources)?;
        all_selected.extend(selected.iter().cloned());
        runs.push((rule, policy, selected));
    }
    let link = facts.map(|facts| Link::new(facts, graph, Some((root, session, all_selected))));
    for (rule, policy, selected) in runs {
        for path in selected {
            let result = check_file(
                root,
                &path,
                link.as_ref(),
                sources,
                rule.message.as_deref(),
                policy,
            );
            if let Some(session) = session {
                if let Some(chunk) = session.capture_check_result(RULE_ID, result)? {
                    diagnostics.append(chunk);
                }
            } else {
                diagnostics.append(result?);
            }
        }
    }
    if !defer_suppression {
        super::suppress_rule_findings_with_sources(root, &mut diagnostics.findings, sources);
        super::suppress_rule_findings_with_sources(root, &mut diagnostics.advisories, sources);
    }
    super::sort_findings(&mut diagnostics.findings);
    super::sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}
