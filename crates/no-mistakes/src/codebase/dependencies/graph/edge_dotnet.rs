fn collect_dotnet_edges_with_diagnostics(
    root: &Path,
    all_files: &[PathBuf],
    config_options: Option<&GraphConfigOptions>,
    prepared_facts: Option<&crate::codebase::dotnet::DotnetFactMap>,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    interner: &PathInterner,
) -> (Vec<Edge>, Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>) {
    let Some(config_options) = config_options else {
        return (Vec::new(), Vec::new());
    };
    if config_options.dotnet_projects.is_empty() {
        return (Vec::new(), Vec::new());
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
    if let Some(store) = sources {
        facts.projects.keys().for_each(|path| store.use_msbuild_project(path));
    }
    let diagnostics = dotnet_project_diagnostics(facts);

    let mut edges = Vec::new();
    collect_dotnet_using_edges(facts, &mut edges, interner);
    collect_dotnet_reference_edges(facts, &mut edges, interner);
    collect_dotnet_project_edges(facts, &mut edges, interner);
    collect_dotnet_dependency_file_edges(facts, all_files, sources, &mut edges, interner);
    collect_dotnet_route_edges(root, facts, config_options, &mut edges, interner);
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
        for source in &project.compile_files {
            edges.push((
                NodeId::file_in(interner, source),
                NodeId::file_in(interner, &project.project_path),
                EdgeKind::DotnetProjectDependency,
            ));
        }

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

fn collect_dotnet_using_edges(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let mut project_globals: HashMap<&Path, std::collections::BTreeSet<&str>> = HashMap::new();
    for (project_path, project) in &facts.projects {
        let entry = project_globals.entry(project_path.as_path()).or_default();
        entry.extend(project.usings.iter().map(String::as_str));
        if let Some(files) = facts.files_by_project.get(project_path) {
            for file in files.iter().filter_map(|p| facts.files.get(p)) {
                entry.extend(file.global_usings.iter().map(String::as_str));
            }
        }
    }
    for file in facts.files.values() {
        let allowed_projects = dotnet_file_scope(facts, file);
        let mut usings: std::collections::BTreeSet<&str> =
            file.usings.iter().map(String::as_str).collect();
        for project in file.project.iter().chain(&file.uncertain_resolution_projects) {
            if let Some(globals) = project_globals.get(project.as_path()) {
                usings.extend(globals.iter().copied());
            }
        }
        for using in usings {
            if let Some(target_files) = facts.files_by_namespace.get(using) {
                let target_files = scoped_dotnet_target_files(facts, target_files, &allowed_projects);
                push_dotnet_file_edges(edges, &file.path, &target_files, EdgeKind::DotnetUsing, interner);
            }
        }
    }
}

fn collect_dotnet_reference_edges(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for file in facts.files.values() {
        let allowed_projects = dotnet_file_scope(facts, file);
        for reference in &file.references {
            if let Some(target_files) = facts.declarations.get(reference) {
                let target_files = scoped_dotnet_target_files(facts, target_files, &allowed_projects);
                push_dotnet_file_edges(
                    edges,
                    &file.path,
                    &target_files,
                    EdgeKind::DotnetReference,
                    interner,
                );
            }
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "edge_dotnet_tests.rs"]
mod edge_dotnet_tests;
