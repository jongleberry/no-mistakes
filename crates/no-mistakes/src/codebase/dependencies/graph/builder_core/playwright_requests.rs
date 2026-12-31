use super::{GraphEdgeBuildInputs, ImportResolution, TsFactLookup, TsFactMap, TsFactPlan};
use crate::codebase::ts_routes::refs::{PlaywrightRequestTarget, PlaywrightTestOrigin, RouteRef};
use crate::codebase::ts_source::facts::domain::ProjectHttpCall;
use crate::codebase::ts_source::SourceStore;
use crate::fetch::types::SkippedHttpHelperReason;
use crate::fx::FxHashSet;
use crate::playwright::analysis::context::TestProjectDiscovery;
use dashmap::DashMap;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[path = "playwright_requests_imports.rs"]
mod imports;
#[path = "playwright_requests_url.rs"]
mod urls;

pub(crate) use imports::{load_playwright_projects_for_server, resolved_playwright_route_refs};

pub(in crate::codebase::dependencies::graph) fn project_local_facts(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    fact_plan: TsFactPlan,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    sources: &Arc<SourceStore>,
) -> Option<TsFactMap> {
    let paths = edge_inputs.graph_files.indexable();
    let shells = edge_inputs
        .plan
        .process
        .then(|| super::local_shells(paths, facts, resolver))
        .flatten();
    let pw = project(edge_inputs, fact_plan, facts, resolver, sources);
    match (shells, pw) {
        (None, None) => None,
        (Some(map), None) | (None, Some(map)) => Some(map),
        (Some(shells), Some(pw)) => {
            let mut merged: Vec<(PathBuf, crate::codebase::ts_source::facts::TsFileFacts)> =
                Vec::new();
            let mut seen = FxHashSet::default();
            for (path, mut file) in shells {
                if let Some(pw_file) = pw.get(&path) {
                    file.route_refs.clone_from(&pw_file.route_refs);
                    file.project_http_calls.clone_from(&pw_file.project_http_calls);
                }
                seen.insert(path.clone());
                merged.push((path, file));
            }
            for (path, file) in pw {
                if !seen.contains(&path) {
                    merged.push((path, file));
                }
            }
            Some(TsFactMap::from_iter_with_plan(merged, TsFactPlan::default()))
        }
    }
}

pub(super) fn project(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    fact_plan: TsFactPlan,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    sources: &Arc<SourceStore>,
) -> Option<TsFactMap> {
    if !fact_plan.route_refs {
        return None;
    }
    let paths = edge_inputs.graph_files.indexable();
    let has_requests = paths.iter().any(|path| {
        facts
            .get_ts_facts(path)
            .is_some_and(|file| !file.playwright_routes.requests.is_empty())
    });
    if !has_requests {
        return None;
    }
    let projects = load_playwright_projects(edge_inputs, sources);
    let cache: DashMap<(PathBuf, String, String), bool> = DashMap::new();
    let entries: Vec<_> = paths
        .par_iter()
        .filter_map(|path| {
            let file = facts.get_ts_facts(path)?;
            if file.playwright_routes.requests.is_empty() {
                return None;
            }
            let applicable = urls::applicable_projects(edge_inputs.root, path, &projects);
            let base = urls::base_urls_for(&applicable);
            let mut output = file.clone();
            let mut warned: FxHashSet<usize> = output
                .project_http_calls
                .iter()
                .filter_map(|call| match call {
                    ProjectHttpCall::Skipped(skipped)
                        if skipped.reason == SkippedHttpHelperReason::PlaywrightRequest =>
                    {
                        Some(skipped.line)
                    }
                    _ => None,
                })
                .collect();
            for call in &file.playwright_routes.requests {
                let verified = match &call.origin {
                    PlaywrightTestOrigin::Playwright => true,
                    PlaywrightTestOrigin::Imported { source, imported } => {
                        imports::is_playwright_test_import_cached(
                            path, source, imported, facts, resolver, &cache,
                        )
                    }
                };
                if !verified {
                    continue;
                }
                match urls::resolve_target(&call.target, &base) {
                    urls::TargetResolution::Refs(patterns) => {
                        if matches!(call.target, PlaywrightRequestTarget::Relative(_)) && base.any_missing {
                            urls::push_warning_once(&mut output.project_http_calls, &mut warned, call.line);
                        }
                        for pattern in patterns {
                            urls::push_route_ref_once(
                                &mut output.route_refs,
                                RouteRef { pattern, file: call.file.clone(), line: call.line, method: call.method.clone() },
                            );
                        }
                    }
                    urls::TargetResolution::Warn => {
                        urls::push_warning_once(&mut output.project_http_calls, &mut warned, call.line);
                    }
                    urls::TargetResolution::Silent => {}
                }
            }
            let changed = output.route_refs.len() != file.route_refs.len()
                || output.project_http_calls.len() != file.project_http_calls.len();
            changed.then(|| (path.clone(), output))
        })
        .collect();
    (!entries.is_empty()).then(|| TsFactMap::from_iter_with_plan(entries, TsFactPlan::default()))
}

fn load_playwright_projects(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    sources: &Arc<SourceStore>,
) -> Vec<TestProjectDiscovery> {
    let mut specs: Vec<(&[PathBuf], Option<&str>)> = edge_inputs
        .playwright_settings
        .settings
        .iter()
        .filter(|s| !s.playwright_configs.is_empty())
        .map(|s| (s.playwright_configs.as_slice(), s.project.as_deref()))
        .collect();
    if specs.is_empty() {
        if let Some(options) = edge_inputs.config_options {
            if !options.playwright_configs.is_empty() {
                specs.push((options.playwright_configs.as_slice(), None));
            }
        }
    }
    load_playwright_projects_from_specs(
        edge_inputs.root,
        &specs,
        edge_inputs.tsconfig,
        edge_inputs.tsconfig_catalog,
        sources,
    )
}

pub(super) fn load_playwright_projects_from_specs(
    root: &Path,
    specs: &[(&[PathBuf], Option<&str>)],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
    catalog: Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
    sources: &Arc<SourceStore>,
) -> Vec<TestProjectDiscovery> {
    if specs.is_empty() {
        return Vec::new();
    }
    let mut graph_projects =
        crate::playwright::playwright_config::GraphProjects::new(tsconfig, Arc::clone(sources));
    graph_projects.catalog = catalog;
    let stub = crate::playwright::config::Settings::default();
    let mut out = Vec::new();
    for (configs, project) in specs {
        let Ok(loaded) = crate::playwright::playwright_config::load_selected(
            root,
            configs,
            *project,
            Some(sources.as_ref()),
            Some(&graph_projects),
        ) else {
            continue;
        };
        if let Ok(built) =
            crate::playwright::analysis::discover::build_project_discovery(root, &stub, &loaded)
        {
            out.extend(built);
        }
    }
    out
}
