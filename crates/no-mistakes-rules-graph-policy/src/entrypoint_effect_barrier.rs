//! Configured entrypoint-to-effect reachability with module/export barriers.
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::rules::call_site_allow;
use no_mistakes_core::codebase::rules::RuleFinding;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::Path;

mod analysis;
mod callbacks;
mod config;
mod options;
mod prerequisites;
mod trace;

#[cfg(test)]
mod tests;

pub fn validate_rule(
    rule: &no_mistakes_core::config::v2::schema::RuleDef,
    config: &NoMistakesConfig,
) -> Result<()> {
    config::validate(&rule.strict_rule_options()?, config)
}

use options::Options;
pub use options::RULE_ID;

pub fn check_with_graph_and_session(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
    sources: Option<&no_mistakes_core::codebase::ts_source::SourceStore>,
    inferred_roots: Option<&no_mistakes_core::codebase::config::InferredRoots>,
    session: Option<&no_mistakes_core::codebase::analysis_session::AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    let normalized = no_mistakes_core::codebase::ts_resolver::normalize_path(root);
    let root = normalized.as_path();
    let mut findings = Vec::new();
    for application in config.rule_applications(RULE_ID) {
        let options: Options = application.try_rule_options()?;
        config::validate(&options, config)?;
        let filter = call_site_allow::filter(root, config, application, sources)?;
        let audit = no_mistakes_core::codebase::rules::allow_audit::AllowAudit::new_files(
            root,
            config,
            application,
            sources,
            "allow",
            options.allow.len(),
        );
        let mut inferred = inferred_roots.cloned().unwrap_or_default();
        let target_roots = no_mistakes_core::codebase::rules::target_roots_with_inferred(
            root,
            config,
            application,
            &mut inferred,
        );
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
    no_mistakes_core::codebase::rules::sort_findings(&mut findings);
    Ok(findings)
}
