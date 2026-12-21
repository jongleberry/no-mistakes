use super::{application_scope, check_rule_application, union_allowed_set, Options, RULE_ID};
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::config::v2::NoMistakesConfig;
use anyhow::{bail, Result};
use std::path::Path;

pub fn eligible_partial_graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    super::try_graph_plan(config)
        .ok()
        .flatten()
        .filter(|plan| plan.is_lazy_import_plan())
}

pub(super) fn validate_shared_graph_plan(
    root: &Path,
    config_path: Option<&Path>,
    shared: &crate::codebase::check_facts::CheckFactMap,
    prepared_graph: Option<&crate::codebase::dependencies::graph::PreparedGraphConfig>,
    plan: GraphBuildPlan,
) -> Result<()> {
    let (required_graph_plan, _) = match prepared_graph {
        Some(prepared) => {
            crate::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_prepared(
                root, plan, prepared,
            )
        }
        None => {
            crate::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_config(
                root,
                plan,
                config_path,
            )
        }
    };
    if !shared.graph_plan().covers(required_graph_plan) {
        bail!(
            "shared check facts are missing graph facts required by {RULE_ID}; collect facts with forbidden_dependencies::graph_plan before calling run_check_with_facts"
        );
    }
    Ok(())
}

pub struct PreparedConfig<'a> {
    pub path: Option<&'a Path>,
    pub sources: Option<&'a crate::codebase::ts_source::SourceStore>,
    pub session: Option<&'a crate::codebase::analysis_session::AnalysisSession>,
}

pub(super) fn report_dotnet_solution_errors(
    root: &Path,
    graph: &DepGraph,
    plan: GraphBuildPlan,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<()> {
    if !plan.dotnet || graph.dotnet_solution_errors().is_empty() {
        return Ok(());
    }
    for error in graph.dotnet_solution_errors() {
        let rel = std::path::PathBuf::from(crate::codebase::ts_source::relative_slash_path(
            root,
            &error.path,
        ));
        if let Some(session) = session.filter(|s| s.partial_checks_enabled()) {
            session.record_check_failure(crate::codebase::check_outcome::CheckFailure {
                consumer: RULE_ID.to_string(),
                file: Some(rel),
                property: None,
                message: error.message.clone(),
            });
        } else {
            return Err(crate::codebase::check_outcome::CheckInputFailure::source(
                rel,
                error.message.clone(),
            )
            .into());
        }
    }
    Ok(())
}

pub fn check_with_prepared_facts_and_graph(
    root: &Path,
    config: &NoMistakesConfig,
    prepared: PreparedConfig<'_>,
    shared: &crate::codebase::check_facts::CheckFactMap,
    prepared_graph: Option<&crate::codebase::dependencies::graph::PreparedGraphConfig>,
    inferred_roots: Option<&crate::codebase::config::InferredRoots>,
    graph: &DepGraph,
) -> Result<Vec<RuleFinding>> {
    let applications = config.rule_applications(RULE_ID);
    if applications.is_empty() {
        return Ok(Vec::new());
    }
    let opts_list: Vec<Options> = applications
        .iter()
        .map(|rule| rule.try_rule_options())
        .collect::<Result<_>>()?;
    let plan = GraphBuildPlan::from_allowed(union_allowed_set(&opts_list).as_ref());
    validate_shared_graph_plan(root, prepared.path, shared, prepared_graph, plan)?;
    let file_universe = shared
        .graph_file_universe()
        .iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .collect::<crate::fx::PathSet>();
    let mut findings = Vec::new();
    for (rule, opts) in applications.iter().zip(opts_list.iter()) {
        findings.extend(check_rule_application(
            root,
            config,
            rule,
            opts,
            graph,
            application_scope(inferred_roots, Some(&file_universe), prepared.sources),
        )?);
    }
    report_dotnet_solution_errors(root, graph, plan, prepared.session)?;
    no_mistakes_rule_kernel::finding::sort_findings(&mut findings);
    Ok(findings)
}
