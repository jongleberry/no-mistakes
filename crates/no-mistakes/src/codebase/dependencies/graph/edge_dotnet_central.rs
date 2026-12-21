/// Nested MSBuild props/targets manifests (`Directory.Packages.props`,
/// `Directory.Build.props`, `Directory.Build.targets`) do not inherit an
/// ancestor automatically. Retain nearest-ancestor and explicit `<Import>`
/// chains in the canonical graph.
fn collect_dotnet_central_import_edges(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    all_files: &[PathBuf],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    collect_msbuild_ancestor_edges(
        facts,
        all_files,
        sources,
        "Directory.Packages.props",
        |_| true,
        edges,
        interner,
    );
}

fn collect_dotnet_directory_build_edges(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    all_files: &[PathBuf],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for (file_name, is_targets) in [
        ("Directory.Build.props", false),
        ("Directory.Build.targets", true),
    ] {
        let files: std::collections::BTreeSet<PathBuf> = all_files
            .iter()
            .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some(file_name))
            .cloned()
            .collect();
        if files.is_empty() {
            continue;
        }
        let enabled = |p: &crate::codebase::dotnet::DotnetProjectFacts| {
            if is_targets {
                p.import_directory_build_targets
            } else {
                p.import_directory_build_props
            }
        };
        for project in facts.projects.values().filter(|p| enabled(p)) {
            if let Some(nearest) = nearest_msbuild_file(&project.project_dir, &files) {
                edges.push((
                    NodeId::file_in(interner, &project.project_path),
                    NodeId::file_in(interner, &nearest),
                    EdgeKind::DotnetProjectDependency,
                ));
            }
        }
        collect_msbuild_ancestor_edges(facts, all_files, sources, file_name, enabled, edges, interner);
    }
}

fn collect_msbuild_ancestor_edges(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    all_files: &[PathBuf],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    file_name: &str,
    enabled: impl Fn(&crate::codebase::dotnet::DotnetProjectFacts) -> bool,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let files: std::collections::BTreeSet<PathBuf> = all_files
        .iter()
        .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some(file_name))
        .cloned()
        .collect();
    let mut pending = facts
        .projects
        .values()
        .filter(|project| enabled(project))
        .filter_map(|project| nearest_msbuild_file(&project.project_dir, &files))
        .collect::<std::collections::BTreeSet<_>>();
    // Explicit project imports are independent of automatic Directory.Build discovery.
    if file_name == "Directory.Packages.props" {
        pending.extend(facts.projects.keys().cloned());
    }
    if pending.is_empty() {
        return;
    }
    let visible_files: crate::fx::FxHashSet<&Path> =
        all_files.iter().map(PathBuf::as_path).collect();
    let mut visited = std::collections::BTreeSet::new();
    while let Some(current) = pending.pop_first() {
        if !visited.insert(current.clone()) {
            continue;
        }
        let Some(source) = crate::codebase::ts_source::SourceStore::read_optional(sources, &current)
        else {
            continue;
        };
        for imported in crate::codebase::dotnet::central_package_imports(
            &current,
            &source,
            &visible_files,
            &files,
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
