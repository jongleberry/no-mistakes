/// Nested MSBuild props/targets manifests (`Directory.Packages.props`,
/// `Directory.Build.props`, `Directory.Build.targets`) do not inherit an
/// ancestor automatically. Retain explicit `DirectoryBuild*Path` overrides,
/// nearest-ancestor discovery, and explicit `<Import>` chains in the graph.
fn collect_dotnet_central_import_edges(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    all_files: &[PathBuf],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let files = msbuild_files_named(all_files, "Directory.Packages.props");
    let mut pending = facts
        .projects
        .values()
        .filter_map(|project| nearest_msbuild_file(&project.project_dir, &files))
        .collect::<std::collections::BTreeSet<_>>();
    // Explicit project imports are independent of automatic Directory.Build discovery.
    pending.extend(facts.projects.keys().cloned());
    let visible_files: crate::fx::FxHashSet<&Path> =
        all_files.iter().map(PathBuf::as_path).collect();
    traverse_msbuild_imports(pending, &visible_files, &files, sources, edges, interner);
}

fn collect_dotnet_directory_build_edges(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    all_files: &[PathBuf],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let visible_files: crate::fx::FxHashSet<&Path> =
        all_files.iter().map(PathBuf::as_path).collect();
    for (file_name, is_targets) in [
        ("Directory.Build.props", false),
        ("Directory.Build.targets", true),
    ] {
        let files = msbuild_files_named(all_files, file_name);
        let enabled = |p: &crate::codebase::dotnet::DotnetProjectFacts| {
            if is_targets {
                p.import_directory_build_targets
            } else {
                p.import_directory_build_props
            }
        };
        let mut pending = std::collections::BTreeSet::new();
        for project in facts.projects.values().filter(|p| enabled(p)) {
            if let Some(selected) =
                resolve_directory_build_file(project, is_targets, &files, &visible_files)
            {
                edges.push((
                    NodeId::file_in(interner, &project.project_path),
                    NodeId::file_in(interner, &selected),
                    EdgeKind::DotnetProjectDependency,
                ));
                pending.insert(selected);
            }
        }
        traverse_msbuild_imports(pending, &visible_files, &files, sources, edges, interner);
    }
}

fn resolve_directory_build_file(
    project: &crate::codebase::dotnet::DotnetProjectFacts,
    is_targets: bool,
    files: &std::collections::BTreeSet<PathBuf>,
    visible_files: &crate::fx::FxHashSet<&Path>,
) -> Option<PathBuf> {
    let override_path = if is_targets {
        &project.directory_build_targets_path
    } else {
        &project.directory_build_props_path
    };
    match override_path {
        crate::codebase::dotnet::DirectoryBuildPath::Auto => {
            nearest_msbuild_file(&project.project_dir, files)
        }
        crate::codebase::dotnet::DirectoryBuildPath::Explicit(path) => {
            visible_files.contains(path.as_path()).then(|| path.clone())
        }
        crate::codebase::dotnet::DirectoryBuildPath::Unresolved(_) => None,
    }
}

fn msbuild_files_named(
    all_files: &[PathBuf],
    file_name: &str,
) -> std::collections::BTreeSet<PathBuf> {
    all_files
        .iter()
        .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some(file_name))
        .cloned()
        .collect()
}

fn traverse_msbuild_imports(
    mut pending: std::collections::BTreeSet<PathBuf>,
    visible_files: &crate::fx::FxHashSet<&Path>,
    ancestor_files: &std::collections::BTreeSet<PathBuf>,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    if pending.is_empty() {
        return;
    }
    let mut visited = std::collections::BTreeSet::new();
    while let Some(current) = pending.pop_first() {
        if !visited.insert(current.clone()) {
            continue;
        }
        // MSBuild names a file it cannot load. Without the SDK, the run warns
        // that its project analysis is static.
        // ast-grep-ignore: no-discarded-source-read
        let Ok(source) =
            crate::codebase::ts_source::SourceStore::read_any_encoding(sources, &current)
        else {
            continue;
        };
        for imported in crate::codebase::dotnet::central_package_imports(
            &current,
            &source,
            visible_files,
            ancestor_files,
        ) {
            pending.insert(imported.clone());
            edges.push((
                NodeId::file_in(interner, &current),
                NodeId::file_in(interner, &imported),
                EdgeKind::DotnetProjectDependency,
            ));
        }
    }
}

fn nearest_msbuild_file(
    project_dir: &Path,
    files: &std::collections::BTreeSet<PathBuf>,
) -> Option<PathBuf> {
    files
        .iter()
        .filter(|file| project_dir.starts_with(file.parent().unwrap_or(file)))
        .max_by_key(|file| file.parent().map_or(0, |parent| parent.components().count()))
        .cloned()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "edge_dotnet_central_tests.rs"]
mod edge_dotnet_central_tests;
