#[derive(Clone, Default)]
struct GraphConfigOptions {
    signature_impact: bool,
    python_lock: bool,
    composer_lock: bool,
    route: crate::codebase::config::RouteOptions,
    queue: crate::codebase::config::QueueOptions,
    http_route: crate::codebase::config::HttpRouteOptions,
    http_call: crate::codebase::config::HttpCallOptions,
    project_route_globset: Option<GlobSet>,
    next_metadata_apps: Vec<crate::server_routes::next_metadata::MetadataApp>,
    next_metadata_active: bool,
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

impl PreparedGraphConfig {
    pub(crate) fn for_signature_impact(mut self) -> Self {
        self.options.get_or_insert_with(Default::default).signature_impact = true;
        self
    }
}
