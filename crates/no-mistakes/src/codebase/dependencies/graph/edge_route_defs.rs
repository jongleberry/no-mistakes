include!("route_gaps.rs");

struct ProjectRouteDefInputs<'a> {
    root: &'a Path,
    all_files: &'a [PathBuf],
    tsconfig: &'a TsConfig,
    tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    route_globset: Option<&'a GlobSet>,
    metadata_apps: &'a [crate::server_routes::next_metadata::MetadataApp],
    metadata_active: bool,
    facts: Option<&'a dyn TsFactLookup>,
    test_filter: Option<&'a crate::codebase::testing_analysis::test_filter::TestFileFilter>,
    session: &'a crate::codebase::analysis_session::AnalysisSession,
}

fn project_route_def_inputs<'a>(
    root: &'a Path,
    all_files: &'a [PathBuf],
    tsconfig: &'a TsConfig,
    tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    facts: Option<&'a dyn TsFactLookup>,
    session: &'a crate::codebase::analysis_session::AnalysisSession,
    config_options: &'a GraphConfigOptions,
) -> ProjectRouteDefInputs<'a> {
    ProjectRouteDefInputs {
        root,
        all_files,
        tsconfig,
        tsconfig_catalog,
        route_globset: config_options.project_route_globset.as_ref(),
        metadata_apps: &config_options.next_metadata_apps,
        metadata_active: config_options.next_metadata_active,
        facts,
        test_filter: config_options.test_filter.as_ref(),
        session,
    }
}

fn project_server_route_defs(
    root: &Path,
    routes: &[crate::server_routes::ServerRoute],
) -> Vec<(PathBuf, String)> {
    let mut defs: Vec<_> = routes
        .iter()
        .flat_map(|route| {
            let file = no_mistakes_invocation::RepoPath::resolve_os_path(root, &route.file);
            route
                .client_matching_patterns()
                .map(|pattern| (file.clone(), pattern))
                .collect::<Vec<_>>()
        })
        .collect();
    defs.sort();
    defs.dedup();
    defs
}

fn collect_project_server_routes(inputs: ProjectRouteDefInputs<'_>) -> ProjectRoutes {
    let route_files: Vec<PathBuf> = inputs
        .all_files
        .par_iter()
        .filter(|path| {
            inputs.route_globset.is_some_and(|globset| {
                path.strip_prefix(inputs.root)
                    .map(|rel| globset.is_match(rel))
                    .unwrap_or(false)
            }) && !inputs
                .test_filter
                .is_some_and(|filter| filter.is_match(inputs.root, path.as_path()))
        })
        .cloned()
        .collect();

    let server_route_plan = TsFactPlan {
        server_routes: inputs.route_globset.is_some(),
        next_mappings: inputs.metadata_active,
        ..TsFactPlan::default()
    };
    let Some(facts) = inputs
        .facts
        .filter(|facts| facts.covers_ts_fact_plan(server_route_plan))
    else {
        return ProjectRoutes::default();
    };
    let hooks = crate::codebase::ts_source::facts::react_analysis::hooks();
    let report = (hooks.project_server_routes)(
        inputs.root,
        inputs.tsconfig,
        inputs.tsconfig_catalog,
        crate::codebase::ts_source::facts::react_analysis::ServerRouteProjectionFiles {
            route_files: &route_files,
            all_files: inputs.all_files,
            metadata_apps: inputs.metadata_apps,
        },
        facts,
        inputs.session,
    );
    ProjectRoutes::from_report(report)
}

fn compile_project_route_globset(project_route_globs: &[String]) -> Option<GlobSet> {
    if project_route_globs.is_empty() {
        return None;
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in project_route_globs {
        let Ok(glob) = GlobBuilder::new(pattern).literal_separator(false).build() else {
            return None;
        };
        builder.add(glob);
    }
    Some(
        builder
            .build()
            .expect("globset with validated project route globs should build"),
    )
}

fn collect_backend_routes_from_graph_inputs(
    root: &Path,
    all_files: &[PathBuf],
    register_object: &str,
    pattern_globset: &GlobSet,
    facts: Option<&dyn TsFactLookup>,
    test_filter: Option<&crate::codebase::testing_analysis::test_filter::TestFileFilter>,
) -> Vec<(PathBuf, String)> {
    let route_files: Vec<PathBuf> = all_files
        .par_iter()
        .filter(|path| {
            path.strip_prefix(root)
                .map(|rel| pattern_globset.is_match(rel))
                .unwrap_or(false)
                && !test_filter.is_some_and(|filter| filter.is_match(root, path.as_path()))
        })
        .cloned()
        .collect();
    let backend_plan = TsFactPlan {
        backend_routes: true,
        ..TsFactPlan::default()
    };
    if let Some(facts) = facts.filter(|facts| facts.covers_ts_fact_plan(backend_plan)) {
        return route_files
            .par_iter()
            .filter_map(|path| {
                facts
                    .get_ts_facts(path)
                    .map(|file_facts| (path, file_facts))
            })
            .flat_map(|(path, file_facts)| {
                file_facts
                    .backend_routes
                    .iter()
                    .filter(|route| route.register_object == register_object)
                    .map(|route| ((*path).clone(), route.route.clone()))
                    .collect::<Vec<_>>()
            })
            .collect();
    }

    crate::codebase::ts_routes::defs_backend::collect_backend_routes_from_files(
        root,
        &route_files,
        register_object,
        pattern_globset,
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "edge_route_defs_tests.rs"]
mod edge_route_defs_tests;
