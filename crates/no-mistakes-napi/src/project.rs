use std::path::{Path, PathBuf};

use super::options::{
    parse_options_value, parse_server_direction, project_roots, react_targets,
    resolve_project_root, to_napi_error, DataPwOptions, EffectsOptions, ProjectOptions,
    RegistryExtensionOptions, RscCallersOptions,
};
use crate::option_fields::SharedOptionsFunction;
use no_mistakes::cli::root_scoped_edge_depth;
use no_mistakes::server_routes::{
    analyze_project_with_prepared, analyze_project_with_prepared_indexed,
    prepare_analysis_with_config, PreparedServerAnalysis,
};

pub(super) fn project_setup(
    function: SharedOptionsFunction,
    options: serde_json::Value,
) -> napi::Result<(ProjectOptions, PathBuf, Option<PathBuf>)> {
    crate::option_fields::reject_unread(function, &options)?;
    let options = parse_options_value::<ProjectOptions>(options)?;
    let root = resolve_project_root(options.root.as_deref()).map_err(to_napi_error)?;
    let tsconfig = options.tsconfig.as_deref().map(PathBuf::from);
    Ok((options, root, tsconfig))
}

/// The options of one server call, its root, and the analysis with its `config`.
fn server_setup(
    function: SharedOptionsFunction,
    options: serde_json::Value,
) -> napi::Result<(ProjectOptions, PathBuf, PreparedServerAnalysis)> {
    let (options, root, tsconfig) = project_setup(function, options)?;
    let config = options.config.as_deref().map(Path::new);
    let prepared =
        prepare_analysis_with_config(&root, tsconfig.as_deref(), config).map_err(to_napi_error)?;
    Ok((options, root, prepared))
}

pub(crate) fn server_routes_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, _, prepared) = server_setup(SharedOptionsFunction::ServerRoutes, options)?;
    let report =
        analyze_project_with_prepared(&prepared, &options.filters).map_err(to_napi_error)?;
    Ok(no_mistakes::cli::json_string(&report))
}

#[path = "route_view.rs"]
mod route_view;
pub(crate) use route_view::RouteView;

pub(crate) fn server_route_list_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, prepared) = server_setup(SharedOptionsFunction::ServerRouteList, options)?;
    let report =
        analyze_project_with_prepared(&prepared, &options.filters).map_err(to_napi_error)?;
    report.warn_diagnostics(&[]);
    let files = report
        .resolve_roots(&root, &project_roots(&options))
        .map_err(to_napi_error)?;
    let routes = report.routes_named(&files);
    Ok(no_mistakes::cli::json_string(&RouteView::routes(
        &options, &report, routes,
    )))
}

pub(crate) fn server_route_edges_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, prepared) = server_setup(SharedOptionsFunction::ServerRouteEdges, options)?;
    let report = analyze_project_with_prepared_indexed(&prepared, &options.filters)
        .map_err(to_napi_error)?;
    let roots = project_roots(&options);
    let depth = root_scoped_edge_depth(&roots, options.depth);
    let spellings = report.resolve_roots(&root, &roots).map_err(to_napi_error)?;
    report.report().warn_diagnostics(&[]);
    let edges = report.edge_view(&spellings, depth);
    Ok(no_mistakes::cli::json_string(&RouteView::edges(
        &options,
        report.report(),
        edges,
    )))
}

pub(crate) fn server_route_related_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, prepared) =
        server_setup(SharedOptionsFunction::ServerRouteRelated, options)?;
    let roots = project_roots(&options);
    if roots.is_empty() {
        return Err(napi::Error::from_reason(
            "files or roots must contain at least one entry".to_string(),
        ));
    }
    let report = analyze_project_with_prepared_indexed(&prepared, &options.filters)
        .map_err(to_napi_error)?;
    let spellings = report.resolve_roots(&root, &roots).map_err(to_napi_error)?;
    let direction = parse_server_direction(options.direction.as_deref()).map_err(to_napi_error)?;
    report.report().warn_diagnostics(&[]);
    let edges = report.related(&spellings, direction);
    Ok(no_mistakes::cli::json_string(&RouteView::edges(
        &options,
        report.report(),
        edges,
    )))
}

include!("project_flow_contracts.rs");

include!("project_query.rs");

pub(crate) fn react_analyze_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(SharedOptionsFunction::ReactAnalyze, options)?;
    let config = options.config.as_deref().map(PathBuf::from);
    let report = no_mistakes::react_traits::run_analyze_with_tsconfig(
        &root,
        config.as_deref(),
        tsconfig.as_deref(),
        &react_targets(&options),
        None,
    )
    .map_err(to_napi_error)?;
    if options.include_diagnostics {
        return Ok(no_mistakes::cli::json_string(&report.report()));
    }
    Ok(no_mistakes::cli::json_string(report.components()))
}

pub(crate) fn react_usages_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(SharedOptionsFunction::ReactUsages, options)?;
    let config = options.config.as_deref().map(PathBuf::from);
    let target = options.target.clone().ok_or_else(|| {
        napi::Error::from_reason("target is required for react usages".to_string())
    })?;
    let include = no_mistakes::react_traits::UsagesInclude::parse(options.include.as_deref())
        .map_err(to_napi_error)?;
    let report = no_mistakes::react_traits::run_usages_with_tsconfig(
        &root,
        config.as_deref(),
        tsconfig.as_deref(),
        &target,
        &react_targets(&options),
        &include,
    )
    .map_err(to_napi_error)?;
    Ok(no_mistakes::cli::json_string(&report))
}

pub(crate) fn react_check_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(SharedOptionsFunction::ReactCheck, options)?;
    let config = options.config.as_deref().map(PathBuf::from);
    let report = no_mistakes::react_traits::run_check_with_tsconfig(
        &root,
        config.as_deref(),
        tsconfig.as_deref(),
        &react_targets(&options),
        options.assert_no_fetch,
    )
    .map_err(to_napi_error)?;
    if options.include_diagnostics {
        return Ok(no_mistakes::cli::json_string(&report.report()));
    }
    let findings = report.judged().map_err(to_napi_error)?;
    Ok(no_mistakes::cli::json_string(findings))
}
