use std::path::{Path, PathBuf};

use super::options::{
    parse_options_value, parse_server_direction, project_roots, resolve_project_root,
    to_napi_error, DataPwOptions, EffectsOptions, ProjectOptions, RegistryExtensionOptions,
    RscCallersOptions,
};
use no_mistakes::cli::{root_scoped_edge_depth, with_root_relative_spellings};

pub(super) fn project_setup(
    options: serde_json::Value,
) -> napi::Result<(ProjectOptions, PathBuf, Option<PathBuf>)> {
    let options = parse_options_value::<ProjectOptions>(options)?;
    let root = resolve_project_root(options.root.as_deref()).map_err(to_napi_error)?;
    let tsconfig = options.tsconfig.as_deref().map(PathBuf::from);
    Ok((options, root, tsconfig))
}

pub(crate) fn server_routes_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(options)?;
    let report =
        no_mistakes::server_routes::analyze_project(&root, tsconfig.as_deref(), &options.filters)
            .map_err(to_napi_error)?;
    Ok(no_mistakes::cli::json_string(&report))
}

pub(crate) fn server_route_list_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(options)?;
    let report =
        no_mistakes::server_routes::analyze_project(&root, tsconfig.as_deref(), &options.filters)
            .map_err(to_napi_error)?;
    let routes = report.routes_named(&with_root_relative_spellings(&root, &options.files));
    Ok(no_mistakes::cli::json_string(&routes))
}

pub(crate) fn server_route_edges_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(options)?;
    let report = no_mistakes::server_routes::analyze_project_indexed(
        &root,
        tsconfig.as_deref(),
        &options.filters,
    )
    .map_err(to_napi_error)?;
    let roots = project_roots(&options);
    let depth = root_scoped_edge_depth(&roots, options.depth);
    let edges = report.edge_view(&with_root_relative_spellings(&root, &roots), depth);
    Ok(no_mistakes::cli::json_string(&edges))
}

pub(crate) fn server_route_related_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(options)?;
    let roots = project_roots(&options);
    if roots.is_empty() {
        return Err(napi::Error::from_reason(
            "files or roots must contain at least one entry".to_string(),
        ));
    }
    let report = no_mistakes::server_routes::analyze_project_indexed(
        &root,
        tsconfig.as_deref(),
        &options.filters,
    )
    .map_err(to_napi_error)?;
    let direction = parse_server_direction(options.direction.as_deref()).map_err(to_napi_error)?;
    let edges = report.related(&with_root_relative_spellings(&root, &roots), direction);
    Ok(no_mistakes::cli::json_string(&edges))
}

include!("project_flow_contracts.rs");

include!("project_query.rs");

pub(crate) fn react_analyze_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(options)?;
    let config = options.config.as_deref().map(PathBuf::from);
    let report = no_mistakes::react_traits::run_analyze_with_tsconfig(
        &root,
        config.as_deref(),
        tsconfig.as_deref(),
        &options.targets,
        options.depth,
    )
    .map_err(to_napi_error)?;
    if options.include_diagnostics {
        return Ok(no_mistakes::cli::json_string(&report.report()));
    }
    Ok(no_mistakes::cli::json_string(report.components()))
}

pub(crate) fn react_usages_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(options)?;
    let config = options.config.as_deref().map(PathBuf::from);
    let target = options.target.ok_or_else(|| {
        napi::Error::from_reason("target is required for react usages".to_string())
    })?;
    let include = no_mistakes::react_traits::UsagesInclude::parse(options.include.as_deref())
        .map_err(to_napi_error)?;
    let report = no_mistakes::react_traits::run_usages_with_tsconfig(
        &root,
        config.as_deref(),
        tsconfig.as_deref(),
        &target,
        &options.targets,
        &include,
    )
    .map_err(to_napi_error)?;
    Ok(no_mistakes::cli::json_string(&report))
}

pub(crate) fn react_check_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(options)?;
    let config = options.config.as_deref().map(PathBuf::from);
    let report = no_mistakes::react_traits::run_check_with_tsconfig(
        &root,
        config.as_deref(),
        tsconfig.as_deref(),
        &options.targets,
        options.assert_no_fetch,
    )
    .map_err(to_napi_error)?;
    if options.include_diagnostics {
        return Ok(no_mistakes::cli::json_string(&report.report()));
    }
    let findings = report.judged().map_err(to_napi_error)?;
    Ok(no_mistakes::cli::json_string(findings))
}
