use super::{diagnostics_with_prepared_facts_and_graph, Options, RULE_ID};
use anyhow::{bail, Result};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, NodeId};
use no_mistakes_core::codebase::dependencies::EdgeKind;
use no_mistakes_core::codebase::dotnet::DotnetSolutionDiagnostic;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) struct ApplicationScope<'a> {
    pub(super) inferred_roots: Option<&'a no_mistakes_core::codebase::config::InferredRoots>,
    pub(super) file_universe: Option<&'a no_mistakes_core::fx::PathSet>,
    pub(super) sources: Option<&'a SourceStore>,
    pub(super) facts: Option<&'a no_mistakes_core::codebase::check_facts::CheckFactMap>,
}

pub(super) fn application_scope<'a>(
    inferred_roots: Option<&'a no_mistakes_core::codebase::config::InferredRoots>,
    file_universe: Option<&'a no_mistakes_core::fx::PathSet>,
    sources: Option<&'a SourceStore>,
) -> ApplicationScope<'a> {
    ApplicationScope {
        inferred_roots,
        file_universe,
        sources,
        facts: None,
    }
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
    shared: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    prepared_graph: Option<&no_mistakes_core::codebase::dependencies::graph::PreparedGraphConfig>,
    plan: GraphBuildPlan,
) -> Result<()> {
    let (required_graph_plan, _) = match prepared_graph {
        Some(prepared) => {
            no_mistakes_core::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_prepared(
                root, plan, prepared,
            )
        }
        None => {
            no_mistakes_core::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_config(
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

pub use no_mistakes_core::codebase::rules::forbidden_dependencies::PreparedConfig;

pub(super) fn application_dotnet_diagnostics(
    graph: &DepGraph,
    reached_files: &no_mistakes_core::fx::FxHashSet<PathBuf>,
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
    let extra_projects: no_mistakes_core::fx::FxHashSet<PathBuf> = if allowed
        .is_some_and(|set| !set.contains(&EdgeKind::DotnetProjectDependency))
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
        no_mistakes_core::fx::fx_set()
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
    session: Option<&no_mistakes_core::codebase::analysis_session::AnalysisSession>,
) -> Result<()> {
    if diagnostics.is_empty() {
        return Ok(());
    }
    diagnostics
        .sort_by(|left, right| (&left.path, &left.message).cmp(&(&right.path, &right.message)));
    diagnostics.dedup();
    for error in diagnostics {
        let rel = PathBuf::from(no_mistakes_core::codebase::ts_source::relative_slash_path(
            root,
            &error.path,
        ));
        if let Some(session) = session.filter(|s| s.partial_checks_enabled()) {
            session.record_check_failure(no_mistakes_core::codebase::check_outcome::CheckFailure {
                consumer: RULE_ID.to_string(),
                file: Some(rel),
                property: None,
                message: error.message,
            });
        } else {
            return Err(
                no_mistakes_core::codebase::check_outcome::CheckInputFailure::source(
                    rel,
                    error.message,
                )
                .into(),
            );
        }
    }
    Ok(())
}

pub fn check_with_prepared_facts_and_graph(
    root: &Path,
    config: &NoMistakesConfig,
    prepared: PreparedConfig<'_>,
    shared: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    prepared_graph: Option<&no_mistakes_core::codebase::dependencies::graph::PreparedGraphConfig>,
    inferred_roots: Option<&no_mistakes_core::codebase::config::InferredRoots>,
    graph: &DepGraph,
) -> Result<Vec<RuleFinding>> {
    let diagnostics = diagnostics_with_prepared_facts_and_graph(
        root,
        config,
        prepared,
        shared,
        prepared_graph,
        inferred_roots,
        graph,
    )?;
    Ok(diagnostics.findings)
}

/// Whether a read with an unknown target could use an allowed entry. A read in
/// a module-level closure counts only for the rule that reaches its file:
/// nearly every repository has a test body with a dynamic path.
pub(super) fn may_read_unknown_resource(
    graph: &DepGraph,
    reached_files: &no_mistakes_core::fx::PathSet,
) -> bool {
    graph
        .resource_diagnostics()
        .iter()
        .any(|read| !read.module_closure || reached_files.contains(&read.consumer))
}
