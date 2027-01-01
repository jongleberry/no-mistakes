//! Opt-in check for fresh idempotency keys generated inside retry callbacks.

mod analyze;
mod extract;
mod facts;
mod link;
mod options;
mod report;
#[cfg(test)]
mod tests;

use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::host::{
    module_catalog, resolve_modules, selected_rule_files, GraphRuleRequest,
};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::any::Any;
use std::path::PathBuf;

pub use options::RULE_ID;

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    options::validate(&rule.strict_rule_options()?).map(drop)
}

pub fn collect_program_opaque(
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    semantic: Option<&oxc_semantic::Semantic<'_>>,
) -> Box<dyn Any + Send + Sync> {
    Box::new(extract::collect(source, program, semantic))
}

pub fn check_with_graph(
    request: &GraphRuleRequest<'_>,
    session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    let applications = request.config.rule_applications(RULE_ID);
    if applications.is_empty() {
        return Ok(AnalysisDiagnostics::default());
    }
    let Some(graph) = request.dependency_graph else {
        anyhow::bail!("{RULE_ID} requires the canonical import graph");
    };
    let root = normalize_path(request.root);
    let owned_sources;
    let sources = match request.sources {
        Some(sources) => sources,
        None => {
            owned_sources =
                no_mistakes_core::codebase::rules::source_store_for_files(request.shared.files());
            &owned_sources
        }
    };
    let mut diagnostics = AnalysisDiagnostics::default();
    for application in applications {
        let policy = request
            .config
            .effective_rule_analysis(application)?
            .unanalyzable;
        let compiled = options::validate(&application.try_rule_options()?)?;
        let selected: Vec<PathBuf> = selected_rule_files(
            &root,
            request.config,
            application,
            request.shared.graph_file_universe(),
        )?
        .into_iter()
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| {
                    matches!(
                        ext,
                        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "cts"
                    )
                })
        })
        .map(|path| normalize_path(&path))
        .collect();
        let catalog = module_catalog(request.tsconfig_catalog, Some(sources), session);
        let resolved =
            resolve_modules(&root, compiled.module_specifiers(), request.shared, catalog)?;
        let link = link::Link::new(request.shared, graph, &resolved, &compiled);
        let chunk = check_application(
            &root,
            &selected,
            &link,
            sources,
            application.message.as_deref(),
            policy,
        );
        if let Some(session) = session {
            if let Some(part) = session.capture_check_result(RULE_ID, chunk)? {
                diagnostics.append(part);
            }
        } else {
            diagnostics.append(chunk?);
        }
    }
    no_mistakes_rule_kernel::finding::sort_findings(&mut diagnostics.findings);
    no_mistakes_rule_kernel::finding::sort_findings(&mut diagnostics.advisories);
    diagnostics.findings.dedup();
    diagnostics.advisories.dedup();
    Ok(diagnostics)
}

fn check_application(
    root: &std::path::Path,
    selected: &[PathBuf],
    link: &link::Link<'_>,
    sources: &SourceStore,
    message: Option<&str>,
    policy: no_mistakes_core::config::v2::Unanalyzable,
) -> Result<AnalysisDiagnostics> {
    let mut out = AnalysisDiagnostics::default();
    for path in selected {
        out.append(report::check_file(
            root, path, link, sources, message, policy,
        )?);
    }
    Ok(out)
}
