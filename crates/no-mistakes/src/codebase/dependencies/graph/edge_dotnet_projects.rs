fn push_dotnet_project_input_edges(
    project: &crate::codebase::dotnet::DotnetProjectFacts,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    push_dotnet_file_edges(
        edges,
        &project.project_path,
        &project.item_links,
        EdgeKind::DotnetProjectDependency,
        interner,
    );
    push_dotnet_file_edges(
        edges,
        &project.project_path,
        &project.copied_files,
        EdgeKind::DotnetProjectDependency,
        interner,
    );
    push_dotnet_file_edges(
        edges,
        &project.project_path,
        &project.build_inputs,
        EdgeKind::DotnetProjectDependency,
        interner,
    );
}

fn push_dotnet_compile_edges(
    project: &crate::codebase::dotnet::DotnetProjectFacts,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for source in &project.compile_files {
        edges.push((
            NodeId::file_in(interner, source),
            NodeId::file_in(interner, &project.project_path),
            EdgeKind::DotnetProjectDependency,
        ));
    }
}

fn collect_dotnet_project_edges(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for project in facts.projects.values() {
        push_dotnet_project_input_edges(project, edges, interner);
        // ProjectReference is a project-level relationship, not an inferred
        // source-symbol relationship. Keep it even when the project has no
        // parseable source files so reverse impact traversal reaches dependents.
        for reference in &project.project_references {
            edges.push((
                NodeId::file_in(interner, &project.project_path),
                NodeId::file_in(interner, reference),
                EdgeKind::DotnetProjectDependency,
            ));
        }
        for package in &project.package_references {
            edges.push((
                NodeId::file_in(interner, &project.project_path),
                NodeId::module_in(interner, package),
                EdgeKind::DotnetProjectDependency,
            ));
        }

        let Some(source_files) = facts.files_by_project.get(&project.project_path) else {
            continue;
        };
        // Steps from a library leave the .feature files as the tests here. A
        // scenario names no symbol, so any file of the project can hold a hook.
        // The project file carries the packages, even with no `.cs` file here.
        let scenarios = facts
            .feature_projects
            .get(&project.project_path)
            .filter(|found| !found.own_steps);
        for source in scenarios.iter().flat_map(|found| &found.files) {
            let kind = EdgeKind::DotnetProjectDependency;
            push_dotnet_file_edges(edges, source, source_files, kind, interner);
            edges.push((
                NodeId::file_in(interner, source),
                NodeId::file_in(interner, &project.project_path),
                kind,
            ));
        }
        let mut test_files: Vec<&PathBuf> = source_files
            .iter()
            .filter(|path| {
                facts
                    .files
                    .get(*path)
                    .is_some_and(|file| file.has_test_methods)
            })
            .collect();
        let assembly_files: std::collections::BTreeSet<PathBuf> = source_files
            .iter()
            .filter(|path| {
                facts
                    .files
                    .get(*path)
                    .is_some_and(|file| file.has_assembly_attribute)
            })
            .cloned()
            .collect();
        if !assembly_files.is_empty() {
            for &source in &test_files {
                push_dotnet_file_edges(
                    edges,
                    source,
                    &assembly_files,
                    EdgeKind::DotnetProjectDependency,
                    interner,
                );
            }
        }
        test_files.extend(scenarios.into_iter().flat_map(|found| &found.files));
        if test_files.is_empty() {
            continue;
        }
        // A source edit can reach a suite through intermediate projects
        // without any symbol references. Exclude the suite itself on cycles.
        let mut dependencies = dotnet_project_scope(facts, &project.project_path);
        dependencies.remove(&project.project_path);
        for reference in dependencies {
            if let Some(target_files) = facts.files_by_project.get(&reference) {
                for &source in &test_files {
                    push_dotnet_file_edges(
                        edges,
                        source,
                        target_files,
                        EdgeKind::DotnetProjectDependency,
                        interner,
                    );
                }
            }
        }
    }
}

fn push_dotnet_file_edges(
    edges: &mut Vec<Edge>,
    source: &Path,
    target_files: &std::collections::BTreeSet<PathBuf>,
    kind: EdgeKind,
    interner: &PathInterner,
) {
    for target in target_files {
        if target != source {
            edges.push((
                NodeId::file_in(interner, source),
                NodeId::file_in(interner, target),
                kind,
            ));
        }
    }
}

fn configured_dotnet_projects(
    root: &Path,
    config_options: Option<&GraphConfigOptions>,
    plan: GraphBuildPlan,
) -> Vec<(PathBuf, bool)> {
    config_options
        .filter(|_| plan.dotnet)
        .into_iter()
        .flat_map(|options| &options.dotnet_projects)
        .map(|project| {
            (
                crate::codebase::ts_resolver::normalize_path(
                    &no_mistakes_invocation::RepoPath::resolve_os_path(root, &project.project),
                ),
                project.test,
            )
        })
        .collect()
}

fn sort_dotnet_diagnostics(
    diagnostics: &mut Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>,
) {
    diagnostics
        .sort_by(|left, right| (&left.path, &left.message).cmp(&(&right.path, &right.message)));
    diagnostics.dedup();
}
