use crate::fetches::analyze::resolve::relative_string;
use crate::fetches::analyze::routes::collect_layout_chain_files_from_visible;
use crate::fetches::pipeline::cache::Cache;
use crate::fetches::pipeline::route_analysis::{check_route_matches, RouteMatchContext};
use crate::fetches::pipeline::target::TargetSpec;
use crate::fetches::report::types::RouteReport;
use anyhow::Result;
use no_mistakes::fetch::PreparedImports;
use no_mistakes::routes;
use std::collections::HashSet;
use std::path::Path;

pub(crate) struct AnalyzeRoutesContext<'a> {
    pub(crate) target_specs: &'a [TargetSpec],
    pub(crate) frontend_root: &'a Path,
    pub(crate) root: &'a Path,
    pub(crate) cache: &'a mut Cache,
    pub(crate) session: &'a no_mistakes::codebase::analysis_session::AnalysisSession,
    pub(crate) parsed_files: &'a mut no_mistakes::fetch::ParsedFileCache,
    pub(crate) prepared: PreparedImports<'a>,
}

/// The reports for one app's routes, and the targets they matched.
pub(crate) fn analyze_routes(
    all_routes: Vec<routes::Route>,
    context: AnalyzeRoutesContext<'_>,
) -> Result<(Vec<RouteReport>, HashSet<String>)> {
    let AnalyzeRoutesContext {
        target_specs,
        frontend_root,
        root,
        cache,
        session,
        parsed_files,
        prepared,
    } = context;
    let mut reports = Vec::new();
    let mut matched_targets: HashSet<String> = HashSet::new();

    for route in all_routes {
        let route_is_page = route.file.file_stem().and_then(|s| s.to_str()) == Some("page");
        let wrapper_files = if route_is_page {
            collect_layout_chain_files_from_visible(
                &route.file,
                frontend_root,
                prepared.visible_files,
            )
            .into_iter()
            .filter_map(|path| path.canonicalize().ok())
            .collect::<Vec<_>>()
        } else {
            Vec::new()
        };

        let (matched, newly_matched) = check_route_matches(
            &route,
            target_specs,
            &wrapper_files,
            RouteMatchContext {
                session,
                parsed_files,
                root,
                prepared,
            },
        )?;

        for t in newly_matched {
            matched_targets.insert(t);
        }

        if !matched {
            continue;
        }

        let fetches =
            no_mistakes::fetch::collect_route_fetches_from_visible_with_facts_and_session(
                session,
                &route,
                frontend_root,
                root,
                cache,
                parsed_files,
                prepared,
            )?;

        reports.push(RouteReport {
            route: route.pattern,
            file: relative_string(root, &route.file),
            api_calls: fetches,
        });
    }

    Ok((reports, matched_targets))
}
