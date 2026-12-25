use super::{allow_audit::MissingFiles};
use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, NodeId};
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use helpers::{edge_kind_str, effective_allowed_edges, repro_command};
use std::path::Path;

mod config_check;
mod first_import;
mod helpers;
mod shared;
mod supplemental;
pub use config_check::check_with_config;
pub use shared::{
    check_with_prepared_facts_and_graph, eligible_partial_graph_plan, PreparedConfig,
};
use shared::{union_allowed_set, ApplicationScope};

pub const RULE_ID: &str = "forbidden-dependencies";

pub(in crate::codebase::rules) mod options;
mod selectors;
pub(in crate::codebase::rules) mod validate;
use options::Options;

/// Resolves the `DepGraph`'s `GraphConfigOptions` via default `--config`
/// discovery. Callers that already have an explicit `config_path` in scope
/// must use [`check_with_config`] instead, or a custom config changing
/// route/http/queue/dotnet/swift/terraform graph settings is silently
/// ignored for this rule's graph build.
pub fn check(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig_path: Option<&Path>,
) -> Result<Vec<RuleFinding>> {
    check_with_config(root, config, None, tsconfig_path)
}

/// Builds the graph plan with the historical default fallback for malformed
/// options. Check entrypoints should use [`try_graph_plan`] instead.
pub fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    let applications = config.rule_applications(RULE_ID);
    if applications.is_empty() {
        return None;
    }
    let opts_list: Vec<Options> = applications
        .iter()
        .map(|rule| rule.rule_options())
        .collect();
    let union_allowed = union_allowed_set(&opts_list);
    Some(GraphBuildPlan::from_allowed(union_allowed.as_ref()))
}

/// Fallible graph-plan construction for check, CLI, and N-API request paths.
pub fn try_graph_plan(config: &NoMistakesConfig) -> Result<Option<GraphBuildPlan>> {
    let applications = config.rule_applications(RULE_ID);
    if applications.is_empty() {
        return Ok(None);
    }
    let opts_list: Vec<Options> = applications
        .iter()
        .map(|rule| rule.try_rule_options())
        .collect::<Result<_>>()?;
    let union_allowed = union_allowed_set(&opts_list);
    Ok(Some(GraphBuildPlan::from_allowed(union_allowed.as_ref())))
}

fn check_rule_application(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &crate::config::v2::schema::RuleDef,
    opts: &Options,
    graph: &DepGraph,
    scope: ApplicationScope<'_>,
) -> Result<(
    Vec<RuleFinding>,
    Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>,
)> {
    let anchor = ConfigAnchor::resolve(root, config, scope.sources, rule);
    let (module_matcher, file_matcher) = match helpers::config_matchers(&anchor, opts) {
        Ok(matchers) => matchers,
        Err(findings) => return Ok((findings, Vec::new())),
    };
    let selectors = match selectors::Selectors::new(root, &anchor, opts) {
        Ok(selectors) => selectors,
        Err(finding) => return Ok((vec![*finding], Vec::new())),
    };
    let allowed = effective_allowed_edges(opts);
    let mut inferred = scope.inferred_roots.cloned().unwrap_or_default();
    let source_filter =
        super::path_filter::RulePathFilter::new_with_inferred(root, config, rule, &mut inferred)?;
    let mut findings = Vec::new();
    let mut checked = Vec::new();
    let mut reached_files = crate::fx::fx_set();
    let mut first_import = first_import::FirstImport::new(graph, scope.facts, allowed.as_ref());
    for (resolved_path, root_str) in selectors.select(graph, scope.file_universe) {
        if !source_filter.is_match(&resolved_path) {
            continue;
        }
        checked.push(resolved_path.clone());
        reached_files.insert(resolved_path.clone());
        let file = no_mistakes_invocation::RepoPath::slash_portable_display(
            resolved_path.strip_prefix(root).unwrap_or(&resolved_path),
        );
        let root_node = NodeId::file(resolved_path.clone());
        let entries = match scope.file_universe {
            Some(universe) => {
                graph.deps_of_in_file_universe(&[root_node], None, allowed.as_ref(), universe)
            }
            None => graph.deps_of(&[root_node], None, allowed.as_ref()),
        };
        for entry in &entries {
            if let Some(path) = entry.node.as_file() {
                reached_files.insert(path.to_path_buf());
            }
            let matched_via = match &entry.node {
                NodeId::Module(spec) => module_matcher
                    .as_ref()
                    .and_then(|m| m.matched_via(spec.as_ref(), &entry.via)),
                NodeId::File(path) | NodeId::Symbol { file: path, .. } => file_matcher
                    .as_ref()
                    .is_some_and(|m| {
                        let rel = path.strip_prefix(root).unwrap_or(path);
                        m.is_match(no_mistakes_invocation::RepoPath::slash_portable_display(rel))
                            && !selectors.allows(&resolved_path, path)
                    })
                    .then(|| entry.via.clone()),
                NodeId::QueueJob { .. }
                | NodeId::WorkflowJob { .. }
                | NodeId::WorkflowStep { .. }
                | NodeId::TrpcProcedure { .. } => None,
            };
            let Some(matched_via) = matched_via else { continue };
            let target_name = no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(&entry.node.display_name(root)));
            let via: Vec<String> = matched_via.iter().map(edge_kind_str).collect();
            let kind = match &entry.node {
                NodeId::Module(_) => "module",
                _ => "file",
            };
            let repro = repro_command(&file, &target_name, &entry.node, &opts.relationships);
            findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: file.clone(),
                line: 1,
                message: format!(
                    "{root_str} reaches forbidden {kind} '{target_name}' via {}{}. \
                     Reproduce: {repro}",
                    via.join(","),
                    first_import.describe(&resolved_path, &entry.node),
                ),
                import: Some(via.join(",")),
                target: Some(target_name),
            });
        }
        supplemental::collect_supplemental_findings(
            graph,
            &entries,
            &supplemental::OriginSupplementalContext {
                root,
                resolved_path: &resolved_path,
                root_str,
                file: &file,
                allowed: allowed.as_ref(),
                module_matcher: module_matcher.as_ref(),
                file_matcher: file_matcher.as_ref(),
                selectors: &selectors,
            },
            &mut first_import,
            &mut findings,
        );
    }
    let app_dotnet_diags =
        shared::application_dotnet_diagnostics(graph, &reached_files, allowed.as_ref());
    let missing = MissingFiles::new_with_inferred(root, config, rule, scope.sources, &inferred);
    findings.extend(selectors.audit(
        (&anchor, config, rule),
        opts,
        graph,
        scope.sources,
        scope.file_universe,
        (
            &checked,
            missing.as_ref(),
            !app_dotnet_diags.is_empty()
                || shared::may_read_unknown_resource(graph, &reached_files)
                || helpers::reaches_unread_markdown(allowed.as_ref(), scope.sources, &reached_files),
        ),
    ));
    Ok((findings, app_dotnet_diags))
}

#[cfg(test)]
mod tests;
