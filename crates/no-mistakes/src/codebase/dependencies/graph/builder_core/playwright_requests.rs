use super::{GraphEdgeBuildInputs, ImportResolution, TsFactLookup, TsFactMap, TsFactPlan};
use crate::codebase::ts_routes::refs::{PlaywrightRequestTarget, PlaywrightTestOrigin, RouteRef};
use crate::codebase::ts_source::facts::domain::ProjectHttpCall;
use crate::codebase::ts_source::SourceStore;
use crate::fetch::types::SkippedHttpHelperReason;
use crate::fx::FxHashSet;
use crate::playwright::analysis::context::TestProjectDiscovery;
use dashmap::DashMap;
use rayon::prelude::*;
use std::path::PathBuf;
use std::sync::Arc;

#[path = "playwright_requests_imports.rs"]
mod imports;
#[path = "playwright_requests_url.rs"]
mod urls;
#[path = "playwright_request_projects.rs"]
mod projects;
use projects::load_playwright_projects;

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
    let cache: DashMap<imports::FixtureCacheKey, imports::Fixture> = DashMap::new();
    let entries: Vec<_> = paths
        .par_iter()
        .filter_map(|path| {
            let file = facts.get_ts_facts(path)?;
            if file.playwright_routes.requests.is_empty() {
                return None;
            }
            let base = projects.base_urls(edge_inputs.root, path);
            let mut output = file.clone();
            let mut warned: FxHashSet<usize> = output
                .project_http_calls
                .iter()
                .filter_map(|call| match call {
                    ProjectHttpCall::Skipped(skipped)
                        if matches!(skipped.reason, SkippedHttpHelperReason::PlaywrightRequest(_)) =>
                    {
                        Some(skipped.line)
                    }
                    _ => None,
                })
                .collect();
            for call in &file.playwright_routes.requests {
                let fixture = match &call.origin {
                    PlaywrightTestOrigin::Playwright => imports::Fixture::Verified,
                    PlaywrightTestOrigin::Imported { source, imported } => {
                        imports::verify_fixture_cached(
                            path, source, imported, call.custom_fixture.as_ref(), facts, resolver, &cache,
                        )
                    }
                };
                let mut warn_once = |detail| {
                    urls::push_warning_once(
                        &mut output.project_http_calls, &mut warned, call.line,
                        detail,
                    );
                };
                match fixture.resolve(&call.target, &base, call.custom_fixture.is_some()) {
                    urls::TargetResolution::Refs { patterns, warn } => {
                        if warn {
                            warn_once(base.failure.clone());
                        }
                        for pattern in patterns {
                            urls::push_route_ref_once(
                                &mut output.route_refs,
                                RouteRef {
                                    pattern,
                                    file: call.file.clone(),
                                    line: call.line,
                                    method: call.method.clone(),
                                    kind: crate::codebase::ts_routes::refs::RouteRefKind::Request,
                                },
                            );
                        }
                    }
                    urls::TargetResolution::Warn => {
                        warn_once(None);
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
