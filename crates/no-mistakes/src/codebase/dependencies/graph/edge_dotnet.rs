fn collect_dotnet_edges_with_diagnostics(
    root: &Path,
    all_files: &[PathBuf],
    resource_candidates: Option<&[PathBuf]>,
    config_options: Option<&GraphConfigOptions>,
    prepared_facts: Option<&crate::codebase::dotnet::DotnetFactMap>,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    interner: &PathInterner,
) -> (Vec<Edge>, Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>) {
    let Some(config_options) = config_options else {
        return (Vec::new(), Vec::new());
    };
    let mut edges = Vec::new();
    if config_options.dotnet_projects.is_empty() {
        if let Some(facts) = prepared_facts {
            for owner in &facts.discovered_copy_owners {
                push_dotnet_project_input_edges(owner, &mut edges, interner);
                push_dotnet_compile_edges(owner, &mut edges, interner);
            }
        }
        return (edges, Vec::new());
    }
    let owned_facts = prepared_facts.is_none().then(|| {
        crate::codebase::dotnet::collect_dotnet_facts_with_sources(
            root,
            all_files,
            &config_options.dotnet_projects,
            sources,
        )
    });
    let facts = prepared_facts
        .or(owned_facts.as_ref())
        .expect("Dotnet facts are prepared or collected");
    let diagnostics = dotnet_project_diagnostics(facts);

    collect_dotnet_file_reference_edges(facts, &mut edges, interner);
    collect_dotnet_project_edges(facts, &mut edges, interner);
    collect_dotnet_dependency_file_edges(facts, all_files, sources, &mut edges, interner);
    collect_dotnet_route_edges(root, facts, config_options, &mut edges, interner);
    if let Some(resource_candidates) = resource_candidates {
        collect_dotnet_file_read_edges(root, facts, resource_candidates, &mut edges, interner);
    }
    (edges, diagnostics)
}

/// Model the project file, central package versions, and per-project lockfile as
/// canonical dependencies. A change to any of those files is therefore traced
/// through only the projects which consume it instead of forcing a framework
/// fallback.
fn collect_dotnet_dependency_file_edges(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    all_files: &[PathBuf],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let mut lockfiles_by_directory: HashMap<&Path, Vec<&Path>> = HashMap::new();
    for lock in all_files
        .iter()
        .filter(|path| crate::codebase::dotnet::is_dotnet_lockfile(path))
    {
        let directory = lock
            .parent()
            .expect("a visible NuGet lockfile path has a parent");
        lockfiles_by_directory
            .entry(directory)
            .or_default()
            .push(lock);
    }

    for project in facts.projects.values() {
        push_dotnet_compile_edges(project, edges, interner);
        if let Some(lockfiles) = lockfiles_by_directory.get(project.project_dir.as_path()) {
            for lock in lockfiles {
                edges.push((
                    NodeId::file_in(interner, &project.project_path),
                    NodeId::file_in(interner, lock),
                    EdgeKind::DotnetProjectDependency,
                ));
            }
        }

        // A central file can declare GlobalPackageReference items, which apply
        // to every descendant project even when that project has no ordinary
        // PackageReference. Keep the project-to-nearest-central edge for all
        // descendants so an unmodelled central declaration remains scoped to
        // the projects it can affect.
        let central = all_files
            .iter()
            .filter(|path| {
                path.file_name().and_then(|name| name.to_str()) == Some("Directory.Packages.props")
                    && project
                        .project_path
                        .starts_with(path.parent().unwrap_or(path))
            })
            .max_by_key(|path| {
                path.parent()
                    .map_or(0, |parent| parent.components().count())
            });
        if let Some(central) = central {
            edges.push((
                NodeId::file_in(interner, &project.project_path),
                NodeId::file_in(interner, central),
                EdgeKind::DotnetProjectDependency,
            ));
        }
    }

    collect_dotnet_central_import_edges(facts, all_files, sources, edges, interner);
    collect_dotnet_directory_build_edges(facts, all_files, sources, edges, interner);
}

fn collect_dotnet_route_edges(
    root: &Path,
    facts: &crate::codebase::dotnet::DotnetFactMap,
    options: &GraphConfigOptions,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for file in facts.files.values() {
        if !dotnet_route_file_allowed(root, &file.path, options) {
            continue;
        }
        for (_, handler) in &file.route_handlers {
            let name = handler.rsplit('.').next().unwrap_or(handler);
            if let Some(targets) = facts.methods.get(name) {
                push_dotnet_file_edges(edges, &file.path, targets, EdgeKind::RouteRef, interner);
            }
        }
    }
}

fn dotnet_route_file_allowed(root: &Path, path: &Path, options: &GraphConfigOptions) -> bool {
    let Some(globset) = options.project_route_globset.as_ref() else {
        return true;
    };
    let rel = path.strip_prefix(root).unwrap_or(path);
    globset.is_match(no_mistakes_invocation::RepoPath::slash_os_display(rel))
}

include!("edge_dotnet_file_reads.rs");
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "edge_dotnet_tests.rs"]
mod edge_dotnet_tests;
