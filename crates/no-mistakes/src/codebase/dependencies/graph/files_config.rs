pub fn ts_fact_plan_and_context_for_plan(
    root: &Path,
    plan: GraphBuildPlan,
) -> (TsFactPlan, TsFactContext) {
    ts_fact_plan_and_context_for_plan_with_config(root, plan, None)
}

/// Same as [`ts_fact_plan_and_context_for_plan`], but resolves
/// `GraphConfigOptions` from an explicit `--config` path instead of always
/// falling back to default discovery. Callers that already have a
/// `config_path` in scope (e.g. `check_runner`, `forbidden_dependencies`'s
/// shared-facts path) must use this, not the config-insensitive variant —
/// otherwise the `TsFactPlan`/`TsFactContext` used to *collect* facts can
/// disagree with the `GraphConfigOptions` the `DepGraph` build itself later
/// resolves from the same `config_path`, silently missing backend
/// route/http/queue facts a custom config enables.
pub fn ts_fact_plan_and_context_for_plan_with_config(
    root: &Path,
    plan: GraphBuildPlan,
    config_path: Option<&Path>,
) -> (TsFactPlan, TsFactContext) {
    let options = graph_config_options_for_plan_with_config(root, plan, config_path);
    (
        effective_ts_fact_plan(plan, options.as_ref()),
        ts_fact_context_from_options(root, plan, options.as_ref()),
    )
}

#[derive(Clone, Default)]
struct GraphConfigOptions {
    python_lock: bool,
    composer_lock: bool,
    route: crate::codebase::config::RouteOptions,
    queue: crate::codebase::config::QueueOptions,
    http_route: crate::codebase::config::HttpRouteOptions,
    http_call: crate::codebase::config::HttpCallOptions,
    project_route_globset: Option<GlobSet>,
    playwright_configs: Vec<PathBuf>,
    http_client_helpers: Arc<Vec<crate::fetch::helpers::HttpClientHelper>>,
    test_filter: Option<crate::codebase::testing_analysis::test_filter::TestFileFilter>,
    rewrites: Vec<crate::config::v2::schema::RewriteRule>,
    project_queues_configured: bool,
    plan_project_queues: bool,
    plan_project_queue_library: Option<no_mistakes_queue_engine::extract_model::QueueLibrary>,
    queue_project_factory_names: Vec<String>,
    queue_diff_facts: HashMap<PathBuf, no_mistakes_queue_engine::extract::FileFacts>,
    queue_diff_failures: Vec<PathBuf>,
    dotnet_projects: Vec<crate::codebase::dotnet::DotnetConfigProject>,
    dotnet_solution_errors: Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>,
    swift_packages: Vec<String>,
    swift_toolchain_version: Option<String>,
    swift_xcode: crate::config::v2::schema::XcodeConfig,
    python_packages: Vec<String>,
    export_readers: Option<Arc<crate::fx::PathSet>>,
    python_correspondence_source_directories: Vec<(crate::fx::PathSet, Vec<String>)>,
    go_build: Option<crate::config::v2::schema::GoBuild>,
    go_modules: Vec<String>,
    rust_packages: Vec<String>,
    rails_apps: Vec<String>,
    php_apps: Vec<String>,
    php_framework: Option<String>,
    java_packages: Vec<String>,
    kotlin_packages: Vec<String>,
    elixir_apps: Vec<String>,
    dart_packages: Vec<String>,
    queue_enqueues: Vec<String>,
    queue_workers: Vec<String>,
    /// The files the TypeScript queue edges may join.
    queue_file_scope: crate::queue::file_scope::QueueFileScope,
    queue_cluster: Option<String>,
    queue_glob_clusters: HashMap<String, Option<String>>,
    trpc_routers: Vec<String>,
    terraform: crate::config::v2::schema::TerraformConfig,
    ci: crate::config::v2::schema::CiConfig,
    generated_sources: Vec<crate::config::v2::schema::GeneratedSourceConfig>,
    assertion_owners: Vec<crate::config::v2::schema::RuleDef>,
}

fn graph_config_options(root: &Path) -> Option<GraphConfigOptions> {
    graph_config_options_with_config(root, None)
}

fn graph_config_options_with_config(
    root: &Path,
    config_path: Option<&Path>,
) -> Option<GraphConfigOptions> {
    graph_config_options_with_config_and_session(root, config_path, None, None)
}

fn graph_config_options_from_loaded(
    root: &Path,
    config: &crate::codebase::config::Config,
    v2_config: &crate::config::v2::NoMistakesConfig,
    visible_paths: &[PathBuf],
) -> GraphConfigOptions {
    graph_config_options_from_loaded_with_test_filter(root, config, v2_config, visible_paths, None)
}

fn graph_config_options_from_loaded_with_test_filter(
    root: &Path,
    config: &crate::codebase::config::Config,
    v2_config: &crate::config::v2::NoMistakesConfig,
    visible_paths: &[PathBuf],
    test_filter: Option<crate::codebase::testing_analysis::test_filter::TestFileFilter>,
) -> GraphConfigOptions {
    let project_route_globs = ConfigView::new(v2_config).server_route_globs();
    let test_filter = Some(
        test_filter
            .unwrap_or_else(|| crate::codebase::testing_analysis::test_filter::TestFileFilter::new(root, v2_config)),
    );
    // Union of every configured frontend app's rewrites. #624 was caused by
    // this list being sourced from whichever `type: nextjs` project sorted
    // first. `frontend_apps_lenient` resolves each `type: nextjs` project
    // independently and skips only the ones whose root can't be inferred,
    // so one app's ambiguous root no longer discards every other app's
    // rewrites too — this is a best-effort convenience list, not a
    // Playwright rule execution, so per-app skip-on-error is intentional.
    let mut rewrites = Vec::new();
    for app in crate::config::v2::frontend_apps_lenient(root, v2_config, visible_paths) {
        rewrites.extend(app.rewrites);
    }
    let rewrites = dedup_rewrites(rewrites);
    let dotnet = crate::codebase::dotnet::configured_projects_with_diagnostics(
        root,
        &v2_config.tests.dotnet,
    );
    GraphConfigOptions {
        python_lock: false,
        composer_lock: false,
        route: config.rule_options("route-consistency"),
        queue: config.rule_options("queue-dashboard-reachability"),
        http_route: config.rule_options("http-route-static-paths"),
        http_call: config.rule_options("http-call-static-paths"),
        project_route_globset: compile_project_route_globset(&project_route_globs),
        playwright_configs: resolve_graph_playwright_configs(root, Some(v2_config), visible_paths),
        http_client_helpers: Arc::new(crate::fetch::configured_http_client_helpers(&v2_config.tests.playwright.http_client_helpers)),
        test_filter,
        rewrites,
        project_queues_configured: crate::check_tasks::queues_configured(v2_config),
        plan_project_queues: false,
        plan_project_queue_library: None,
        queue_project_factory_names: v2_config.queues.factories.queue_names(),
        queue_diff_facts: HashMap::new(),
        queue_diff_failures: Vec::new(),
        dotnet_projects: dotnet.projects,
        dotnet_solution_errors: dotnet.solution_errors,
        swift_packages: v2_config.tests.swift.packages.clone(),
        swift_toolchain_version: v2_config.tests.swift.toolchain_version.clone(),
        swift_xcode: v2_config.tests.swift.xcode.clone(),
        python_packages: v2_config.tests.python.packages.clone(),
        export_readers: crate::codebase::rules::test_correspondence::export_readers(root, v2_config, visible_paths).map(Arc::new),
        python_correspondence_source_directories: crate::codebase::rules::test_correspondence::python_source_directories(root, v2_config, visible_paths),
        go_build: v2_config.tests.go.build.clone(),
        go_modules: v2_config.tests.go.modules.clone(),
        rust_packages: v2_config.tests.rust.packages.clone(),
        rails_apps: v2_config.tests.rails.apps.clone(),
        php_apps: v2_config.tests.php.apps.clone(),
        php_framework: v2_config.tests.php.framework.clone(),
        java_packages: v2_config.tests.java.packages.clone(),
        kotlin_packages: v2_config.tests.kotlin.packages.clone(),
        elixir_apps: v2_config.tests.elixir.apps.clone(),
        dart_packages: v2_config.tests.dart.packages.clone(),
        queue_enqueues: flatten_queue_globs(v2_config, prefixed_queue_globs_enqueues),
        queue_workers: flatten_queue_globs(v2_config, prefixed_queue_globs_workers),
        queue_file_scope: crate::queue::file_scope::QueueFileScope::new(root, v2_config, visible_paths),
        queue_cluster: {
            let mut cluster = None;
            for project in v2_config.projects.values() {
                if let Some(value) = project.queues.cluster.clone() {
                    cluster = Some(value);
                    break;
                }
            }
            cluster
        },
        queue_glob_clusters: flatten_queue_glob_clusters(v2_config),
        trpc_routers: flatten_trpc_routers(v2_config),
        terraform: v2_config.infra.terraform.clone(),
        ci: v2_config.ci.clone(),
        generated_sources: v2_config.generated_sources.clone(),
        assertion_owners: v2_config.rule_applications(crate::codebase::testing_analysis::hooks().assertion_owner_rule_id).into_iter().cloned().collect(),
    }
}

include!("files_config_globs.rs");

fn dedup_rewrites(
    mut rewrites: Vec<crate::config::v2::schema::RewriteRule>,
) -> Vec<crate::config::v2::schema::RewriteRule> {
    rewrites.sort_by(|a, b| (&a.source, &a.destination).cmp(&(&b.source, &b.destination)));
    rewrites.dedup_by(|a, b| a.source == b.source && a.destination == b.destination);
    rewrites
}

fn graph_config_options_for_plan_with_config(
    root: &Path,
    plan: GraphBuildPlan,
    config_path: Option<&Path>,
) -> Option<GraphConfigOptions> {
    if !graph_plan_needs_config(plan) {
        return None;
    }
    match config_path {
        Some(_) => graph_config_options_with_config(root, config_path),
        None => graph_config_options(root),
    }
}
