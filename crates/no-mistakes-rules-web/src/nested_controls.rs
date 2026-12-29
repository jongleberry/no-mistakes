//! Checks native HTML controls nested in JSX, directly or through components.
pub mod extract;
mod link;
mod report;
#[cfg(test)]
mod tests;

use anyhow::Result;
use link::Link;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::rules::analysis_policy::unanalyzable_or_advise;
use no_mistakes_core::codebase::rules::{
    selected_rule_files_matching_with_sources, sort_findings, suppress_rule_findings_with_sources,
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::schema::{NoMistakesConfig, RuleDef};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use report::check_file;
use std::path::{Path, PathBuf};

pub use no_mistakes_core::codebase::rules::nested_controls::RULE_ID;

fn selected_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<PathBuf>> {
    selected_rule_files_matching_with_sources(root, config, rule, files, sources, |path| {
        matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("jsx" | "tsx")
        )
    })
}

pub fn collect_program_opaque(
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    semantic: Option<&oxc_semantic::Semantic<'_>>,
) -> Box<dyn std::any::Any + Send + Sync> {
    Box::new(extract::collect(source, program, semantic))
}

/// Entry point of the aggregate check, which holds the canonical graph.
pub fn diagnostics_with_graph(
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
    let mut all_selected = no_mistakes_core::fx::FxHashSet::default();
    for rule in config.rule_applications(RULE_ID) {
        let policy = unanalyzable_or_advise(config, rule)?;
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
        suppress_rule_findings_with_sources(root, &mut diagnostics.findings, sources);
        suppress_rule_findings_with_sources(root, &mut diagnostics.advisories, sources);
    }
    sort_findings(&mut diagnostics.findings);
    sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

#[cfg(test)]
pub(crate) use no_mistakes_core::codebase::rules::nested_controls::{
    check_with_files, required_files,
};
