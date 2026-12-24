use super::{check_rule_application, Options, RULE_ID};
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, NodeId};
use crate::codebase::dependencies::EdgeKind;
use crate::codebase::dotnet::DotnetSolutionDiagnostic;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::config::v2::NoMistakesConfig;
use anyhow::{bail, Result};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) struct ApplicationScope<'a> {
    pub(super) inferred_roots: Option<&'a crate::codebase::config::InferredRoots>,
    pub(super) file_universe: Option<&'a crate::fx::PathSet>,
    pub(super) sources: Option<&'a SourceStore>,
    pub(super) facts: Option<&'a crate::codebase::check_facts::CheckFactMap>,
}

pub(super) fn application_scope<'a>(
    inferred_roots: Option<&'a crate::codebase::config::InferredRoots>,
    file_universe: Option<&'a crate::fx::PathSet>,
    sources: Option<&'a SourceStore>,
) -> ApplicationScope<'a> {
    ApplicationScope { inferred_roots, file_universe, sources, facts: None }
}

pub(super) fn union_allowed_set(opts_list: &[Options]) -> Option<HashSet<EdgeKind>> {
    let mut union = HashSet::new();
    for opts in opts_list {
        union.extend(super::helpers::effective_allowed_edges(opts)?);
    }
    (!union.is_empty()).then_some(union)
}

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

pub(super) fn application_dotnet_diagnostics(
    graph: &DepGraph,
    reached_files: &crate::fx::FxHashSet<PathBuf>,
    allowed: Option<&HashSet<EdgeKind>>,
) -> Vec<DotnetSolutionDiagnostic> {
    if !GraphBuildPlan::from_allowed(allowed).dotnet {
        return Vec::new();
    }
    let mut diagnostics = graph.dotnet_solution_errors().to_vec();
    let project_diags = graph.dotnet_project_diagnostics();
    if project_diags.is_empty() {
        return diagnostics;
    }
    let extra_projects: crate::fx::FxHashSet<PathBuf> =
        if allowed.is_some_and(|set| !set.contains(&EdgeKind::DotnetProjectDependency))
            && !reached_files.is_empty()
        {
            let roots: Vec<NodeId> = reached_files.iter().cloned().map(NodeId::file).collect();
            let edge = HashSet::from([EdgeKind::DotnetProjectDependency]);
            graph
                .deps_of(&roots, None, Some(&edge))
                .into_iter()
                .filter_map(|entry| entry.node.as_file().map(Path::to_path_buf))
                .collect()
        } else {
            crate::fx::fx_set()
        };
    for diag in project_diags {
        if reached_files.contains(&diag.path) || extra_projects.contains(&diag.path) {
            diagnostics.push(diag.clone());
        }
    }
    diagnostics
}

pub(super) fn report_dotnet_diagnostics(
    root: &Path,
    mut diagnostics: Vec<DotnetSolutionDiagnostic>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<()> {
    if diagnostics.is_empty() {
        return Ok(());
    }
    diagnostics.sort_by(|left, right| (&left.path, &left.message).cmp(&(&right.path, &right.message)));
    diagnostics.dedup();
    for error in diagnostics {
        let rel = PathBuf::from(crate::codebase::ts_source::relative_slash_path(
            root,
            &error.path,
        ));
        if let Some(session) = session.filter(|s| s.partial_checks_enabled()) {
            session.record_check_failure(crate::codebase::check_outcome::CheckFailure {
                consumer: RULE_ID.to_string(),
                file: Some(rel),
                property: None,
                message: error.message,
            });
        } else {
            return Err(crate::codebase::check_outcome::CheckInputFailure::source(
                rel,
                error.message,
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
    let mut dotnet_diagnostics = Vec::new();
    for (rule, opts) in applications.iter().zip(opts_list.iter()) {
        let (app_findings, app_diags) = check_rule_application(
            root,
            config,
            rule,
            opts,
            graph,
            ApplicationScope {
                facts: Some(shared),
                ..application_scope(inferred_roots, Some(&file_universe), prepared.sources)
            },
        )?;
        findings.extend(app_findings);
        dotnet_diagnostics.extend(app_diags);
    }
    report_dotnet_diagnostics(root, dotnet_diagnostics, prepared.session)?;
    no_mistakes_rule_kernel::finding::sort_findings(&mut findings);
    Ok(findings)
}

/// Whether a read with an unknown target could use an allowed entry. A read in
/// a module-level closure counts only for the rule that reaches its file:
/// nearly every repository has a test body with a dynamic path.
pub(super) fn may_read_unknown_resource(
    graph: &DepGraph,
    reached_files: &crate::fx::PathSet,
) -> bool {
    graph
        .resource_diagnostics()
        .iter()
        .any(|read| !read.module_closure || reached_files.contains(&read.consumer))
}
