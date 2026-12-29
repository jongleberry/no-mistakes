/// Runner projects parsed once for a request and reused by graph test filters
/// and every framework-specific discovery view.
#[doc(hidden)]
pub struct PreparedTestProjects {
    pub(crate) plain_vitest_json: bool,
    pub unresolved_playwright_projects:
        Vec<crate::codebase::playwright_hooks::UnresolvedPlaywrightProject>,
    pub jest_gaps: BTreeMap<(PathBuf, crate::integration_tests::types::JestGap), u32>,
    pub unresolved_vitest_projects: Vec<(PathBuf, u32)>,
    root: PathBuf,
    reserved_playwright: Option<Vec<ConfigProject>>,
    projects: BTreeMap<TestRunner, std::result::Result<Vec<ConfigProject>, String>>,
    bound_mappers: BTreeMap<(TestRunner, usize), Vec<BoundMapper>>,
    setup_link_aliases: BTreeMap<PathBuf, Vec<PathBuf>>,
    discovery_files: Vec<PathBuf>,
    graph_facts: crate::codebase::ts_source::facts::TsFactMap,
    graph_route_occurrences: BTreeMap<PathBuf, Vec<crate::codebase::playwright_facts::integration::RouteOccurrence>>,
    dotnet_facts: Option<crate::codebase::dotnet::DotnetFactMap>,
    swift_facts: Option<crate::codebase::swift::SwiftFactMap>,
    cargo_targets: Option<cargo_targets::CargoTargets>,
    go_work: Option<go_commands::GoWork>,
}

/// Request-local graph inputs and framework demand used during test-project preparation.
#[doc(hidden)]
pub struct PreparedTestProjectRequest<'a> {
    /// The request's already-filtered candidate universe. Framework projections
    /// borrow this instead of rebuilding it from the visible-path inventory.
    pub discovery_files: &'a [PathBuf],
    pub graph: (
        &'a [PathBuf],
        crate::codebase::ts_source::facts::TsFactPlan,
        crate::codebase::ts_source::facts::TsFactContext,
    ),
    pub sources: std::sync::Arc<crate::codebase::ts_source::SourceStore>,
    pub collect_graph_facts: bool,
    pub playwright: Option<crate::codebase::check_facts::PlaywrightFactPlan>,
    pub preparation_plan: &'a FrameworkPreparationPlan,
}

/// Prepares only the runner project state selected by `preparation_plan`, using
/// the request's canonical source store for runner config and helper reads.
#[doc(hidden)]
pub fn prepare_test_projects_from_visible_with_sources_and_plan(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
    tsconfig_catalog: std::sync::Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
    request: PreparedTestProjectRequest<'_>,
) -> PreparedTestProjects {
    prepare_projects(root, config, visible_paths, tsconfig_catalog, request, SwiftOwnership::Plan)
}

enum SwiftOwnership {
    Manifest,
    Plan,
}

fn prepare_projects(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
    tsconfig_catalog: std::sync::Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
    request: PreparedTestProjectRequest<'_>,
    swift: SwiftOwnership,
) -> PreparedTestProjects {
    let PreparedTestProjectRequest {
        discovery_files,
        graph: (graph_indexable_files, mut graph_plan, graph_context),
        sources,
        collect_graph_facts,
        playwright,
        preparation_plan,
    } = request;
    if playwright.as_ref().is_some_and(|plan| plan.integration_route_settings().next().is_some()) {
        graph_plan.imports = true;
    }
    let discovery_files = discovery_files.to_vec();
    let prepared_dotnet = preparation_plan.contains(TestRunner::Dotnet)
        .then(|| {
            dotnet_projects::dotnet_projects_and_facts_from_visible_with_sources(
                root,
                config,
                visible_paths,
                Some(&sources),
            )
        });
    let prepared_swift = preparation_plan.contains(TestRunner::Swift)
        .then(|| match swift {
            SwiftOwnership::Plan => swift_projects::collect_plan_facts(
                root, &discovery_files, config, Some(&sources),
            ),
            SwiftOwnership::Manifest => crate::codebase::swift::collect_swift_facts_with_config(
                root,
                &discovery_files,
                &config.tests.swift.packages,
                config.tests.swift.toolchain_version.as_deref(),
                &config.tests.swift.xcode,
                Some(&sources),
            ),
        });
    let cargo_targets = preparation_plan.contains(TestRunner::Cargo)
        .then(|| cargo_targets::CargoTargets::prepare(root, config, visible_paths, &sources));
    let go_work = preparation_plan.contains(TestRunner::Go).then(|| go_commands::read_go_work(root, visible_paths, &sources)).flatten();
    let runner_configs = crate::integration_tests::runner_config::prepare_with_catalog_and_sources(
        root,
        config,
        visible_paths,
        std::sync::Arc::clone(&tsconfig_catalog),
        sources,
    );
    let runner_fact_plan = crate::integration_tests::runner_config::RunnerConfigFactPlan {
        integration_discovery: Default::default(),
        root: root.to_path_buf(),
        primary_files: std::collections::HashSet::new(),
        graph_files: graph_indexable_files.iter().cloned().collect(),
        primary_plan: crate::codebase::check_facts::CheckFactPlan::default(),
        graph_plan: crate::codebase::check_facts::CheckFactPlan {
            graph: graph_plan,
            graph_context,
            ..Default::default()
        },
        playwright,
    };
    let mut reserved_playwright = None;
    let ((projects, unresolved_playwright_projects, unresolved_vitest_projects, jest_gaps, plain_vitest_json), helper_facts) =
        runner_configs.with_request_cache(collect_graph_facts.then_some(runner_fact_plan), || {
            let projects = preparation_plan
                .runners()
                .map(|runner| {
                    let projects = if runner == TestRunner::Dotnet {
                        Ok(prepared_dotnet
                            .as_ref()
                            .expect("requested Dotnet projects are prepared")
                            .0
                            .clone())
                    } else if runner == TestRunner::Cargo {
                        Ok(cargo_targets.as_ref().expect("requested Cargo projects are prepared").projects(root))
                    } else if runner == TestRunner::Swift {
                        let facts = prepared_swift.as_ref().expect("requested Swift projects are prepared");
                        Ok(match swift {
                            SwiftOwnership::Manifest => swift_projects::traversal_projects(root, config, facts),
                            SwiftOwnership::Plan => swift_projects::swift_projects_from_facts(root, config, facts),
                        })
                    } else if runner == TestRunner::Playwright {
                        let first = std::cell::OnceCell::new();
                        let known = projects::known_scopes(root, config, runner, visible_paths, &tsconfig_catalog, &first);
                        match (known, first.into_inner()) {
                            (Ok(scopes), Some(error)) => {
                                reserved_playwright = Some(scopes);
                                Err(error)
                            }
                            (result, _) => result.map_err(|error| format!("{error:#}")),
                        }
                    } else {
                        projects::runner_projects_from_visible_with_catalog(
                            root,
                            config,
                            runner,
                            visible_paths,
                            &tsconfig_catalog,
                        )
                        .map_err(|error| format!("{error:#}"))
                    };
                    (runner, projects)
                })
                .collect::<BTreeMap<_, _>>();
            let plain_json = projects.get(&TestRunner::Vitest)
                .and_then(|projects| projects.as_ref().ok())
                .is_some_and(|projects| runner_configs.plain_vitest_json(projects));
            (
                projects,
                crate::integration_tests::runner_config::take_unresolved_projects(),
                crate::integration_tests::runner_config::take_unresolved_vitest_projects(),
                crate::integration_tests::runner_config::take_jest_gaps(),
                plain_json,
            )
        });
    PreparedTestProjects {
        plain_vitest_json,
        unresolved_playwright_projects, unresolved_vitest_projects,
        jest_gaps,
        reserved_playwright,
        root: root.to_path_buf(),
        projects,
        bound_mappers: BTreeMap::new(), setup_link_aliases: BTreeMap::new(),
        discovery_files,
        dotnet_facts: prepared_dotnet.map(|(_, facts)| facts),
        swift_facts: prepared_swift,
        cargo_targets,
        go_work,
        graph_facts: crate::codebase::ts_source::facts::TsFactMap::from_shared_iter_with_plan(
            helper_facts
                .iter()
                .map(|(path, facts)| (path.clone(), std::sync::Arc::clone(&facts.ts))),
            graph_plan,
        ),
        graph_route_occurrences: helper_facts.into_iter().map(|(path, facts)| (path, facts.integration_route_occurrences)).collect(),
    }
}
