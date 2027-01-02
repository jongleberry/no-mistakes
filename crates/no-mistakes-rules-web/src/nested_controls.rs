//! Checks native HTML controls nested in JSX, directly or through components.
mod extract;
#[cfg(test)]
mod interactive_tests;
mod link;
mod report;
#[cfg(test)]
mod tests;

use anyhow::Result;
use link::Link;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use report::check_file;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub use no_mistakes_core::codebase::rules::nested_controls::RULE_ID;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) check_interactive_descendants: bool,
}

pub fn validate_options(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<Options>().map(drop)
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
    let (runs, selected) = crate::react_rule_driver::prepare_runs(
        RULE_ID,
        &["jsx", "tsx"],
        root,
        config,
        files,
        sources,
    )?;
    for run in &runs {
        run.rule.strict_rule_options::<Options>()?;
    }
    let link = facts.map(|facts| Link::new(facts, graph, Some((root, session, selected))));
    let ctx = crate::react_rule_driver::RunContext {
        rule_id: RULE_ID,
        root,
        sources,
        session,
        defer_suppression,
        dedup: false,
    };
    crate::react_rule_driver::finish_runs_with_rule(&ctx, runs, |path, run| {
        let opts: Options = run.rule.strict_rule_options()?;
        check_file(
            root,
            path,
            link.as_ref(),
            sources,
            run.message,
            run.policy,
            opts.check_interactive_descendants,
        )
    })
}
