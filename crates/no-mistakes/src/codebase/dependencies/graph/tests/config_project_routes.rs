use super::*;

fn collect_project_server_route_defs(inputs: ProjectRouteDefInputs<'_>) -> Vec<(PathBuf, String)> {
    let root = inputs.root;
    project_server_route_defs(root, &collect_project_server_routes(inputs).routes)
}

#[test]
fn project_route_globs_drive_graph_route_edges_without_guardrails() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("graph-project-route-config"));
    let tsconfig =
        crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let all_files = GraphFiles::discover(&root).all().to_vec();
    let client = root.join("src/client.ts");
    let route = root.join("backend/api/users.mts");
    let client_route = root.join("backend/api/client.mts");
    let test_route = root.join("backend/api/users.test.mts");
    let ignored_route = root.join("backend/services/ignored.mts");
    let config_options = graph_config_options(&root).unwrap();
    let resolver = crate::codebase::ts_resolver::ImportResolver::new(&tsconfig);

    let project_route_globset = config_options.project_route_globset.as_ref().unwrap();
    assert!(project_route_globset.is_match("backend/api/users.mts"));
    assert!(!project_route_globset.is_match("backend/services/ignored.mts"));

    let fact_plan = effective_ts_fact_plan(
        GraphBuildPlan {
            routes: true,
            ..GraphBuildPlan::default()
        },
        Some(&config_options),
    );
    assert!(fact_plan.route_refs);
    assert!(!fact_plan.backend_routes);
    let fact_context = ts_fact_context_for_plan(
        &root,
        GraphBuildPlan {
            routes: true,
            ..GraphBuildPlan::default()
        },
    );
    let facts = collect_ts_facts_with_context(&all_files, fact_plan, &fact_context);

    let route_edges = collect_route_edges(
        &root,
        &tsconfig,
        &resolver,
        &all_files,
        Some(&facts),
        Some(&config_options),
    );
    assert!(route_edges.iter().any(|(from, to, kind)| {
        *kind == EdgeKind::RouteRef
            && from.as_file() == Some(client.as_path())
            && to.as_file() == Some(route.as_path())
    }));
    assert!(route_edges.iter().all(|(_from, to, kind)| {
        *kind != EdgeKind::RouteRef
            || (to.as_file() != Some(test_route.as_path())
                && to.as_file() != Some(client_route.as_path())
                && to.as_file() != Some(ignored_route.as_path()))
    }));

    let mut invalid_legacy_options = config_options.clone();
    invalid_legacy_options.route.backend_pattern = "[".to_string();
    invalid_legacy_options.route.backend_register_object = "app".to_string();
    let invalid_legacy_route_edges = collect_route_edges(
        &root,
        &tsconfig,
        &resolver,
        &all_files,
        Some(&facts),
        Some(&invalid_legacy_options),
    );
    assert!(invalid_legacy_route_edges.iter().any(|(from, to, kind)| {
        *kind == EdgeKind::RouteRef
            && from.as_file() == Some(client.as_path())
            && to.as_file() == Some(route.as_path())
    }));
}

#[test]
fn configured_project_routes_reuse_prepared_server_facts() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parser-count/project-server-routes"),
    );
    let tsconfig =
        crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let all_files = GraphFiles::discover(&root).all().to_vec();
    let options = graph_config_options(&root).unwrap();
    assert!(options.next_metadata_apps.is_empty());
    assert!(!options.next_metadata_active);
    let route_globset = options.project_route_globset.as_ref().unwrap();
    let plan = GraphBuildPlan {
        routes: true,
        ..GraphBuildPlan::default()
    };
    let fact_plan = effective_ts_fact_plan(plan, Some(&options));
    assert!(fact_plan.server_routes);
    let facts = collect_ts_facts_with_context(
        &all_files,
        fact_plan,
        &ts_fact_context_from_options(&root, plan, Some(&options)),
    );
    assert!(facts[&root.join("backend/api/users.ts")]
        .server_routes
        .is_some());
    assert!(facts[&root.join("src/client.ts")].server_routes.is_none());
    let details = root.join("src/details.ts");
    let routes = &facts[&details].server_routes;
    assert!(routes.is_none());
    // Unselected files should pay for one pointer, independent of the server model.
    assert_eq!(std::mem::size_of_val(routes), std::mem::size_of::<usize>());
    assert!(facts[&root.join("backend/api/ignored.test.ts")]
        .server_routes
        .is_none());

    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let reused = collect_project_server_route_defs(ProjectRouteDefInputs {
        root: &root,
        all_files: &all_files,
        tsconfig: &tsconfig,
        tsconfig_catalog: None,
        route_globset: Some(route_globset),
        metadata_apps: &options.next_metadata_apps,
        metadata_active: options.next_metadata_active,
        facts: Some(&facts),
        test_filter: options.test_filter.as_ref(),
        session: &session,
    });
    assert!(reused.contains(&(root.join("backend/api/users.ts"), "/api/users/:id".into())));

    crate::ast::begin_parse_count(&root);
    let graph = DepGraph::build_with_plan(&root, &tsconfig, plan).unwrap();
    let counts = crate::ast::finish_parse_count(&root);

    assert!(graph
        .dependencies_of_node(&NodeId::file(root.join("src/client.ts")))
        .is_some_and(|edges| edges.iter().any(|(to, kind)| {
            *kind == EdgeKind::RouteRef
                && to.as_file() == Some(root.join("backend/api/users.ts").as_path())
        })));
    assert_eq!(counts.get(&root.join("src/client.ts")), Some(&1));
    assert_eq!(counts.get(&root.join("backend/api/users.ts")), Some(&1));
    assert!(
        counts.values().all(|count| *count == 1),
        "configured graph sources must be parsed once: {counts:#?}"
    );
}

#[test]
fn prepared_project_route_facts_preserve_imported_mounts_and_test_exclusions() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parser-count/project-server-routes-mounted"),
    );
    let tsconfig =
        crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let all_files = GraphFiles::discover(&root).all().to_vec();
    let options = graph_config_options(&root).unwrap();
    let route_globset = options.project_route_globset.as_ref().unwrap();
    let plan = GraphBuildPlan {
        routes: true,
        ..GraphBuildPlan::default()
    };
    let facts = collect_ts_facts_with_context(
        &all_files,
        effective_ts_fact_plan(plan, Some(&options)),
        &ts_fact_context_from_options(&root, plan, Some(&options)),
    );
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();

    let reused = collect_project_server_route_defs(ProjectRouteDefInputs {
        root: &root,
        all_files: &all_files,
        tsconfig: &tsconfig,
        tsconfig_catalog: None,
        route_globset: Some(route_globset),
        metadata_apps: &options.next_metadata_apps,
        metadata_active: options.next_metadata_active,
        facts: Some(&facts),
        test_filter: options.test_filter.as_ref(),
        session: &session,
    });

    assert!(reused.contains(&(
        root.join("backend/api/admin-router.ts"),
        "/api/admin/:id".into()
    )));
    assert!(reused.iter().all(|(file, route)| {
        file != &root.join("backend/api/ignored.test.ts") && route != "/api/test-only"
    }));
}

#[test]
fn workspace_project_routes_resolve_mount_aliases_with_the_owning_tsconfig() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parser-count/project-server-routes-workspace-alias"),
    );
    let plan = GraphBuildPlan {
        routes: true,
        swift: true,
        ..GraphBuildPlan::default()
    };
    let framework_plan = crate::codebase::test_discovery::FrameworkPreparationPlan::for_graph(plan);
    let mut shared =
        crate::codebase::dependencies::SharedTraversalContext::prepare_with_framework_plan(
            root.clone(),
            None,
            None,
            plan,
            framework_plan,
        )
        .unwrap();
    let app = root.join("packages/api/src/app.ts");
    let admin_router = root.join("packages/api/src/routers/admin-router.ts");
    let client = root.join("packages/web/src/client.ts");
    let swift_client = root.join("swift-client/Sources/Client/Endpoint.swift");

    assert_eq!(
        shared
            .tsconfig_catalog()
            .provenance_for(&app)
            .config
            .as_deref(),
        Some(root.join("packages/api/tsconfig.json").as_path())
    );

    let options = graph_config_options(&root).unwrap();
    let all_files = shared.graph_files().all().to_vec();
    let tsconfig = shared.tsconfig().clone();
    let tsconfig_catalog = shared.tsconfig_catalog_arc();
    let session = shared.session_arc();
    let facts = shared.facts();
    let route_defs = collect_project_server_route_defs(ProjectRouteDefInputs {
        root: &root,
        all_files: &all_files,
        tsconfig: &tsconfig,
        tsconfig_catalog: Some(&tsconfig_catalog),
        route_globset: options.project_route_globset.as_ref(),
        metadata_apps: &options.next_metadata_apps,
        metadata_active: options.next_metadata_active,
        facts: Some(facts),
        test_filter: options.test_filter.as_ref(),
        session: &session,
    });
    assert!(route_defs.contains(&(admin_router.clone(), "/api/admin/:id".into())));

    let graph = shared.canonical_graph().unwrap();
    assert!(graph
        .dependencies_of_node(&NodeId::file(client))
        .is_some_and(|edges| edges.iter().any(|(to, kind)| {
            *kind == EdgeKind::RouteRef && to.as_file() == Some(admin_router.as_path())
        })));
    assert!(graph
        .dependencies_of_node(&NodeId::file(swift_client))
        .is_some_and(|edges| edges.iter().any(|(to, kind)| {
            *kind == EdgeKind::HttpCall && to.as_file() == Some(admin_router.as_path())
        })));
}

#[test]
fn project_route_defs_preserve_optional_and_catchall_patterns() {
    let root =
        crate::codebase::ts_resolver::normalize_path(&fixture("graph-project-route-optional"));
    let tsconfig =
        crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let all_files = GraphFiles::discover(&root).all().to_vec();
    let options = graph_config_options(&root).unwrap();
    let plan = GraphBuildPlan {
        routes: true,
        ..GraphBuildPlan::default()
    };
    let facts = collect_ts_facts_with_context(
        &all_files,
        effective_ts_fact_plan(plan, Some(&options)),
        &ts_fact_context_from_options(&root, plan, Some(&options)),
    );
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let defs = collect_project_server_route_defs(ProjectRouteDefInputs {
        root: &root,
        all_files: &all_files,
        tsconfig: &tsconfig,
        tsconfig_catalog: None,
        route_globset: options.project_route_globset.as_ref(),
        metadata_apps: &options.next_metadata_apps,
        metadata_active: options.next_metadata_active,
        facts: Some(&facts),
        test_filter: options.test_filter.as_ref(),
        session: &session,
    });
    let users_route = root.join("backend/api/users.mts");
    assert!(
        defs.contains(&(users_route.clone(), "/api/users/:id?".into())),
        "expected optional route pattern: {defs:#?}"
    );
    assert!(
        defs.contains(&(users_route.clone(), "/files/:path*".into())),
        "expected catch-all route pattern: {defs:#?}"
    );
    let resolver = crate::codebase::ts_resolver::ImportResolver::new(&tsconfig);
    let edges = collect_route_edges(
        &root,
        &tsconfig,
        &resolver,
        &all_files,
        Some(&facts),
        Some(&options),
    );
    for client in [
        "src/users-client.ts",
        "src/files-client.ts",
        "src/manual-client.ts",
        "src/rewrite-users-client.ts",
    ] {
        let client_path = root.join(client);
        assert!(
            edges.iter().any(|(from, to, kind)| {
                *kind == EdgeKind::RouteRef
                    && from.as_file() == Some(client_path.as_path())
                    && to.as_file() == Some(users_route.as_path())
            }),
            "expected RouteRef from {client} to backend/api/users.mts: {edges:#?}"
        );
    }
}

#[test]
fn unknown_autoload_prefix_reaches_the_default_resolver_and_swift_clients() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("fastify-unknown-graph"));
    let tsconfig =
        crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let all_files = GraphFiles::discover(&root).all().to_vec();
    let options = graph_config_options(&root).unwrap();
    let plan = GraphBuildPlan {
        routes: true,
        ..Default::default()
    };
    let facts = collect_ts_facts_with_context(
        &all_files,
        effective_ts_fact_plan(plan, Some(&options)),
        &ts_fact_context_for_plan(&root, plan),
    );
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let route_projection = Arc::new(RouteProjection::default());
    let mut swift = crate::codebase::swift::SwiftFactMap::default();
    let client = root.join("Status.swift");
    swift.files.insert(
        client.clone(),
        crate::codebase::swift::SwiftFileFacts {
            path: client.clone(),
            endpoint_paths: vec!["/status".into()],
            ..Default::default()
        },
    );
    let mut edges = Vec::new();
    collect_swift_http_edges(
        SwiftRouteDefInputs {
            route_projection: route_projection.clone(),
            root: &root,
            tsconfig: &tsconfig,
            tsconfig_catalog: None,
            all_files: &all_files,
            config_options: &options,
            ts_facts: Some(&facts),
            session: &session,
        },
        &swift,
        &mut edges,
        session.interner(),
    );
    assert!(edges.is_empty());
    let gaps = route_projection.finish();
    assert!(gaps
        .clients
        .contains(&(NodeId::file(client), EdgeKind::HttpCall)));
    assert_eq!(gaps.omissions.len(), 1);
    assert!(gaps.omissions[0]
        .affected_files
        .contains("backend/routes/status.ts"));
    let graph = DepGraph::build_with_plan(&root, &tsconfig, plan).unwrap();
    assert_eq!(graph.route_omissions(), gaps.omissions);
}
