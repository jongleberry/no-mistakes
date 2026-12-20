//! Configured entrypoint-to-effect reachability with module/export barriers.
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::rules::call_site_allow;
use crate::codebase::rules::RuleFinding;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::Path;

mod analysis;
mod callbacks;
mod config;
mod prerequisites;
mod trace;

#[cfg(test)]
mod tests;

pub(crate) use config::{graph_plan, validate};
pub use no_mistakes_rules_quality::entrypoint_effect_barrier::RULE_ID;
use no_mistakes_rules_quality::entrypoint_effect_barrier::Options;

pub(crate) fn check_with_graph_and_session(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    inferred_roots: Option<&crate::codebase::config::InferredRoots>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    let normalized = crate::codebase::ts_resolver::normalize_path(root);
    let root = normalized.as_path();
    let mut findings = Vec::new();
    for application in config.rule_applications(RULE_ID) {
        let options: Options = application.try_rule_options()?;
        config::validate(&options, config)?;
        let filter = call_site_allow::filter(root, config, application, sources)?;
        let audit = super::allow_audit::AllowAudit::new_files(
            root,
            config,
            application,
            sources,
            "allow",
            options.allow.len(),
        );
        let mut inferred = inferred_roots.cloned().unwrap_or_default();
        let target_roots = super::target_roots_with_inferred(root, config, application, &mut inferred);
        let selection = config::select(
            root,
            config,
            application,
            sources,
            graph,
            &filter,
            facts.graph_file_universe(),
            &target_roots,
        );
        let configured = selection.configured();
        findings.extend(selection.findings.iter().cloned());
        if configured {
            findings.extend(analysis::analyze(
                root,
                application,
                &options,
                config,
                graph,
                facts,
                &selection,
                &audit,
                session,
            )?);
        }
        findings.extend(call_site_allow::finish(
            root,
            facts,
            sources,
            &filter,
            &options.allow,
            &audit,
        ));
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}
