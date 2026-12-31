pub(super) struct PlanScopeFiles {
    pub(super) discovery_files: Vec<std::path::PathBuf>,
    pub(super) skipped_files: usize,
    pub(super) resource_candidates: Vec<std::path::PathBuf>,
    pub(super) runner_graph_indexable: Vec<std::path::PathBuf>,
}

pub(super) fn discover_plan_scope_files(
    root: &Path,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    visible_paths: &no_mistakes_core::codebase::ts_source::VisiblePathSnapshot,
    root_visible_paths: &[std::path::PathBuf],
    collected: &no_mistakes_core::tests::changed_files::ChangedFiles,
    excluded_configs: &std::collections::HashSet<std::path::PathBuf>,
    links: Option<&no_mistakes_core::codebase::dependencies::graph::LinkedInputs>,
) -> PlanScopeFiles {
    let unskipped_files = no_mistakes_core::codebase::ts_source::discover_files_from_visible(
        root,
        &[],
        root_visible_paths,
    );
    let discovery_files =
        no_mistakes_core::codebase::ts_source::filter_discovered_files_by_skip_directories(
            root,
            &config.filesystem.skip_directories,
            &unskipped_files,
        );
    let skipped_files = unskipped_files.len().saturating_sub(discovery_files.len());
    let mut resource_candidates =
        no_mistakes_core::codebase::ts_source::filter_paths_by_configured_skip_directories(
            root,
            &config.filesystem.skip_directories,
            visible_paths.paths_for(root).as_ref(),
        );
    let unknown: std::collections::HashSet<&str> = collected
        .unknown_files
        .iter()
        .map(|warning| warning.file.as_str())
        .collect();
    // Include non-skipped deleted resources (and working-tree missing manual
    // files known to Git) so reverse impact can follow their phantom nodes.
    resource_candidates.extend(
        collected
            .deleted
            .iter()
            .chain(collected.manual_files.iter().filter(|path| {
                !path.exists()
                    && !unknown.contains(
                        no_mistakes_core::codebase::ts_source::relative_slash_path(root, path).as_str(),
                    )
            }))
            .filter(|path| {
                !no_mistakes_core::codebase::ts_source::is_under_configured_skip_directories(
                    root,
                    path,
                    &config.filesystem.skip_directories,
                )
            })
            .cloned(),
    );
    // A diff may name a visible child of a directory link even when
    // discovery skips its physical parent. Keep the written node.
    if let Some(links) = links {
        resource_candidates.extend(
            collected
                .authoritative_files
                .iter()
                .filter(|path| !links.links.contains_key(*path) && links.project(path).is_some())
                .cloned(),
        );
    }
    let mut runner_graph_indexable: Vec<std::path::PathBuf> = discovery_files
        .iter()
        .filter(|path| {
            no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
                && !excluded_configs.contains(*path)
        })
        .cloned()
        .collect();
    for path in &collected.authoritative_files {
        if no_mistakes_core::codebase::dependencies::extract::is_indexable(path) && path.is_file() {
            runner_graph_indexable.push(path.clone());
        }
    }
    PlanScopeFiles {
        discovery_files,
        skipped_files,
        resource_candidates,
        runner_graph_indexable,
    }
}
