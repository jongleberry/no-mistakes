use super::*;

#[test]
fn graph_config_helpers_require_explicit_prefixes_and_valid_globs() {
    let empty = crate::codebase::ts_resolver::normalize_path(&fixture("graph-empty-route-config"));
    let empty_options = graph_config_options(&empty).unwrap();
    assert!(resolved_backend_prefixes(&empty_options).is_empty());
    assert!(route_backend_prefixes(&empty_options).is_empty());

    let plan = GraphBuildPlan {
        routes: true,
        queues: true,
        http: true,
        ..GraphBuildPlan::default()
    };
    let context = ts_fact_context_from_options(&empty, plan, Some(&empty_options));
    assert!(context.backend_route_extractors.is_empty());
    assert!(context.queue_factory_glob.is_none());
    assert!(context.http_prefixes.is_empty());
    let context_without_options = ts_fact_context_from_options(&empty, plan, None);
    assert!(context_without_options.backend_route_extractors.is_empty());

    let mut manual_context = TsFactContext::new(&empty);
    add_backend_route_extractor(
        &mut manual_context,
        None,
        Some("backend/**/*.mts".to_string()),
    );
    add_backend_route_extractor(&mut manual_context, Some("app".to_string()), None);
    add_backend_route_extractor(
        &mut manual_context,
        Some("app".to_string()),
        Some("[".to_string()),
    );
    assert!(manual_context.backend_route_extractors.is_empty());

    assert!(compile_graph_glob("").is_none());
    assert!(compile_graph_glob("[").is_none());
    assert!(compile_graph_glob("backend/**/*.mts")
        .expect("valid graph glob should compile")
        .is_match(Path::new("backend/api/users.mts")));

    let explicit =
        crate::codebase::ts_resolver::normalize_path(&fixture("graph-default-route-config"));
    let explicit_options = graph_config_options(&explicit).unwrap();
    let explicit_route_prefixes = vec![
        "/api/".to_string(),
        "/prefix/".to_string(),
        "/crawler/".to_string(),
    ];
    assert_eq!(
        resolved_backend_prefixes(&explicit_options),
        vec!["/api/".to_string()]
    );
    assert_eq!(
        route_backend_prefixes(&explicit_options),
        explicit_route_prefixes
    );
    assert!(compile_backend_route_seed_globset(&explicit_options, false, false).is_none());
    assert!(compile_backend_route_seed_globset(&explicit_options, false, true).is_some());
    assert!(compile_backend_route_seed_globset(&explicit_options, true, false).is_some());

    let missing_register_options = GraphConfigOptions {
        assertion_owners: Vec::new(),
        generated_sources: Vec::new(),
        queue_file_scope: Default::default(),
        route: crate::codebase::config::RouteOptions::default(),
        queue: crate::codebase::config::QueueOptions::default(),
        http_route: crate::codebase::config::HttpRouteOptions {
            backend_pattern: "backend/**/*.mts".to_string(),
            register_object: String::new(),
        },
        http_call: crate::codebase::config::HttpCallOptions {
            backend_prefixes: vec!["/api/".to_string()],
        },
        project_route_globset: None,
        http_client_helpers: Default::default(),
        test_filter: None,
        rewrites: vec![],
        queue_project_factory_names: vec![],
        dotnet_projects: vec![],
        dotnet_solution_errors: vec![],
        swift_packages: vec![],
        swift_toolchain_version: None,
        swift_xcode: Default::default(),
        python_packages: vec![],
        export_readers: None,
        python_correspondence_source_directories: Vec::new(),
        go_build: None,
        go_modules: vec![],
        rust_packages: vec![],
        rails_apps: vec![],
        php_apps: vec![],
        php_framework: None,
        java_packages: vec![],
        kotlin_packages: vec![],
        elixir_apps: vec![],
        dart_packages: vec![],
        queue_enqueues: vec![],
        queue_workers: vec![],
        queue_cluster: None,
        queue_glob_clusters: HashMap::new(),
        trpc_routers: Vec::new(),
        terraform: Default::default(),
        ci: crate::config::v2::schema::CiConfig::default(),
    };
    let invalid_glob_options = GraphConfigOptions {
        assertion_owners: Vec::new(),
        generated_sources: Vec::new(),
        queue_file_scope: Default::default(),
        route: crate::codebase::config::RouteOptions::default(),
        queue: crate::codebase::config::QueueOptions::default(),
        http_route: crate::codebase::config::HttpRouteOptions {
            backend_pattern: "[".to_string(),
            register_object: "app".to_string(),
        },
        http_call: crate::codebase::config::HttpCallOptions {
            backend_prefixes: vec!["/api/".to_string()],
        },
        project_route_globset: None,
        http_client_helpers: Default::default(),
        test_filter: None,
        rewrites: vec![],
        queue_project_factory_names: vec![],
        dotnet_projects: vec![],
        dotnet_solution_errors: vec![],
        swift_packages: vec![],
        swift_toolchain_version: None,
        swift_xcode: Default::default(),
        python_packages: vec![],
        export_readers: None,
        python_correspondence_source_directories: Vec::new(),
        go_build: None,
        go_modules: vec![],
        rust_packages: vec![],
        rails_apps: vec![],
        php_apps: vec![],
        php_framework: None,
        java_packages: vec![],
        kotlin_packages: vec![],
        elixir_apps: vec![],
        dart_packages: vec![],
        queue_enqueues: vec![],
        queue_workers: vec![],
        queue_cluster: None,
        queue_glob_clusters: HashMap::new(),
        trpc_routers: Vec::new(),
        terraform: Default::default(),
        ci: crate::config::v2::schema::CiConfig::default(),
    };
    let tsconfig =
        crate::codebase::ts_resolver::load_tsconfig(&explicit.join("tsconfig.json")).unwrap();
    let resolver = crate::codebase::ts_resolver::ImportResolver::new(&tsconfig);
    assert!(collect_route_edges(
        &explicit,
        &tsconfig,
        &resolver,
        &[],
        None,
        Some(&explicit_options),
    )
    .is_empty());
    let empty_store = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    assert!(collect_http_call_edges(
        &explicit,
        None,
        &[],
        &[],
        &[],
        Some(&explicit_options),
        &empty_store,
        &crate::codebase::analysis_session::PathInterner::new()
    )
    .is_empty());

    let queue_options = GraphConfigOptions {
        assertion_owners: Vec::new(),
        generated_sources: Vec::new(),
        queue_file_scope: Default::default(),
        route: crate::codebase::config::RouteOptions::default(),
        queue: crate::codebase::config::QueueOptions {
            queue_pattern: "src/**/*.ts".to_string(),
            factory_specifier: "@app/queue".to_string(),
            factory_function: "createQueue".to_string(),
        },
        http_route: crate::codebase::config::HttpRouteOptions::default(),
        http_call: crate::codebase::config::HttpCallOptions::default(),
        project_route_globset: None,
        http_client_helpers: Default::default(),
        test_filter: None,
        rewrites: vec![],
        queue_project_factory_names: vec![],
        dotnet_projects: vec![],
        dotnet_solution_errors: vec![],
        swift_packages: vec![],
        swift_toolchain_version: None,
        swift_xcode: Default::default(),
        python_packages: vec![],
        export_readers: None,
        python_correspondence_source_directories: Vec::new(),
        go_build: None,
        go_modules: vec![],
        rust_packages: vec![],
        rails_apps: vec![],
        php_apps: vec![],
        php_framework: None,
        java_packages: vec![],
        kotlin_packages: vec![],
        elixir_apps: vec![],
        dart_packages: vec![],
        queue_enqueues: vec![],
        queue_workers: vec![],
        queue_cluster: None,
        queue_glob_clusters: HashMap::new(),
        trpc_routers: Vec::new(),
        terraform: Default::default(),
        ci: crate::config::v2::schema::CiConfig::default(),
    };
    let mut forward = EdgeMap::default();
    test_support::add_queue_edges(
        &explicit,
        &resolver,
        &[],
        None,
        Some(&queue_options),
        &mut forward,
    );
    assert!(forward.is_empty());

    assert!(compile_backend_route_seed_globset(&missing_register_options, true, true).is_none());
    assert!(compile_backend_route_seed_globset(&invalid_glob_options, true, true).is_none());
    assert!(collect_http_call_edges(
        &explicit,
        None,
        &[],
        &[],
        &[],
        Some(&missing_register_options),
        &empty_store,
        &crate::codebase::analysis_session::PathInterner::new()
    )
    .is_empty());
    assert!(collect_http_call_edges(
        &explicit,
        None,
        &[],
        &[],
        &[],
        Some(&invalid_glob_options),
        &empty_store,
        &crate::codebase::analysis_session::PathInterner::new()
    )
    .is_empty());
}

#[test]
fn any_ts_route_file_matches_project_backend_and_next_routes() {
    let make = |options: Option<GraphConfigOptions>| PreparedGraphConfig {
        options,
        plan_http: false,
        plan_routes: false,
        playwright_failed: false,
        unresolved_projects: Default::default(),
        playwright_preparation_failures: Vec::new(),
        playwright_settings: Vec::new(),
        no_page_specs: false,
        navigation_closure: false,
        integration_routes_only: false,
        workspace: Default::default(),
        workflow_documents: None,
        workflow_inputs: None,
    };
    let root = Path::new("/repo");
    let plain = root.join("web/helper.ts");
    let next_route = root.join("web/app/api/orders/route.ts");
    let project_route = root.join("server/orders.ts");
    let backend_route = root.join("backend/handlers/orders.mts");

    assert!(!make(None).any_ts_route_file(root, [next_route.as_path()]));
    assert!(!make(Some(GraphConfigOptions::default()))
        .any_ts_route_file(root, [plain.as_path(), next_route.as_path()]));

    let mut next_opts = GraphConfigOptions::default();
    next_opts.route.frontend_root = "web/app".to_string();
    let next_cfg = make(Some(next_opts));
    assert!(!next_cfg.any_ts_route_file(root, [plain.as_path()]));
    assert!(next_cfg.any_ts_route_file(root, [plain.as_path(), next_route.as_path()]));

    let project_opts = GraphConfigOptions {
        project_route_globset: compile_graph_glob("server/**/*.ts"),
        ..Default::default()
    };
    let project_cfg = make(Some(project_opts));
    assert!(!project_cfg.any_ts_route_file(root, [plain.as_path()]));
    assert!(project_cfg.any_ts_route_file(root, [plain.as_path(), project_route.as_path()]));

    let mut backend_opts = GraphConfigOptions::default();
    backend_opts.http_route.backend_pattern = "backend/**/*.mts".to_string();
    backend_opts.http_route.register_object = "app".to_string();
    let backend_cfg = make(Some(backend_opts));
    assert!(!backend_cfg.any_ts_route_file(root, [plain.as_path()]));
    assert!(backend_cfg.any_ts_route_file(root, [plain.as_path(), backend_route.as_path()]));
}
