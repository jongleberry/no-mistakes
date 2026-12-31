use super::scope_server_routes::ServerRouteProjects;
use globset::GlobSet;
use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::is_under_configured_skip_directories;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::tests::changed_files::ChangedFiles;
use no_mistakes_core::tests::PlanArgs;
use std::path::{Path, PathBuf};

pub(super) fn collect_explicit_inputs(
    root: &Path,
    args: &PlanArgs,
    config: &NoMistakesConfig,
    collected: &ChangedFiles,
    server_route_projects: &ServerRouteProjects,
    backend_route_seed_globset: Option<&GlobSet>,
) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for path in &collected.authoritative_files {
        if is_indexable(path)
            && server_route_projects.contains_project_path(root, path)
            && !server_route_projects.matches_seed_path(root, path, backend_route_seed_globset)
        {
            continue;
        }
        paths.push(normalize_path(path));
    }
    for (index, entrypoint) in args.entrypoints.iter().enumerate() {
        let structured = args
            .entrypoint_symbols
            .get(index)
            .and_then(Option::as_ref)
            .is_some();
        let file_path = if structured {
            PathBuf::from(entrypoint.trim())
        } else {
            no_mistakes_core::codebase::dependencies::parse_entrypoint(entrypoint.trim()).0
        };
        if !file_path.as_os_str().is_empty() {
            paths.push(normalize_path(&no_mistakes_core::config::resolve(
                root, &file_path,
            )));
        }
    }
    paths.retain(|path| {
        path.is_file()
            && !is_under_configured_skip_directories(
                root,
                path,
                &config.filesystem.skip_directories,
            )
    });
    no_mistakes_core::codebase::ts_source::sort_os_str_paths(&mut paths);
    paths.dedup();
    paths
}
