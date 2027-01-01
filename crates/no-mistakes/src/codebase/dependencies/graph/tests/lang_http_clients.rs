#[test]
fn dotnet_only_edge_plan_omits_http_calls() {
    let root = lang_fixture("http-clients");
    let files = lang_files(&root);
    let options = GraphConfigOptions {
        dotnet_projects: vec![crate::codebase::dotnet::DotnetConfigProject {
            name: "api".to_string(),
            project: "dotnet/Api.csproj".to_string(),
            include: Vec::new(),
            exclude: Vec::new(),
            test: false,
        }],
        ..Default::default()
    };
    let edges = collect_dotnet_edges_with_diagnostics(
        &root,
        &files,
        &files,
        true,
        Some(&options),
        None,
        None,
        &PathInterner::default(),
    )
    .0;
    assert!(edges.iter().all(|(_, _, kind)| *kind != EdgeKind::HttpCall));
}

#[test]
fn http_target_globs_apply_to_routes_but_not_to_clients() {
    let root = lang_fixture("http-clients");
    let caller = root.join("python/client.py");
    let included = root.join("go/routes.go");
    let excluded = root.join("dotnet/Routes.cs");
    let calls = ["/users".to_string()];
    let routes = [("/users".to_string(), "ListUsers".to_string())];
    let files = [
        HttpClientFile {
            path: &caller,
            calls: &calls,
            call_facts: &[],
            routes: &[],
            route_facts: &[],
        },
        HttpClientFile {
            path: &included,
            calls: &[],
            call_facts: &[],
            routes: &routes,
            route_facts: &[],
        },
        HttpClientFile {
            path: &excluded,
            calls: &[],
            call_facts: &[],
            routes: &routes,
            route_facts: &[],
        },
    ];
    let options = GraphConfigOptions {
        project_route_globset: compile_project_route_globset(&["go/**".to_string()]),
        ..Default::default()
    };
    let interner = PathInterner::default();
    assert_eq!(
        match_http_clients(&files, &interner, |path| {
            route_file_allowed(&root, path, &options)
        }, std::iter::empty(), &mut Vec::new()),
        [(
            NodeId::file_in(&interner, &caller),
            NodeId::file_in(&interner, &included),
            EdgeKind::HttpCall,
        )]
    );
}

#[test]
fn dotnet_project_diagnostics_report_xml_skipped_and_unresolved_references() {
    let mut facts = crate::codebase::dotnet::DotnetFactMap::default();
    let project_path = PathBuf::from("/repo/src/App/App.csproj");
    facts.projects.insert(
        project_path.clone(),
        crate::codebase::dotnet::DotnetProjectFacts {
            project_path: project_path.clone(),
            xml_error: Some("unexpected EOF".to_string()),
            skipped_imports: ["Skipped MSBuild import `missing.props`".to_string()]
                .into_iter()
                .collect(),
            unresolved_package_references: ["$(DynamicPkg)".to_string()].into_iter().collect(),
            unresolved_project_references: ["$(DynamicProj)".to_string()].into_iter().collect(),
            ..Default::default()
        },
    );
    let diagnostics = dotnet_project_diagnostics(&facts);
    let messages: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(diagnostics.len(), 4);
    assert!(diagnostics.iter().all(|d| d.path == project_path));
    assert!(messages
        .iter()
        .any(|m| m.contains("malformed MSBuild XML: unexpected EOF")));
    assert!(messages
        .iter()
        .any(|m| m.contains("Skipped MSBuild import `missing.props`")));
    assert!(messages
        .iter()
        .any(|m| m.contains("PackageReference Include `$(DynamicPkg)`")));
    assert!(messages
        .iter()
        .any(|m| m.contains("ProjectReference Include `$(DynamicProj)`")));
}

#[test]
fn cross_language_http_and_route_consistency_edges_connect_native_and_ts() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/native-http-route-edges"),
    );
    let graph = DepGraph::build_with_plan(&root, &TsConfig::default(), GraphBuildPlan::all())
        .expect("build cross-language graph");
    let ts_client = root.join("ts-frontend/client.ts");
    let ts_post_client = root.join("ts-frontend/post_client.ts");
    let ts_nav = root.join("ts-frontend/nav.tsx");
    let ts_backend = root.join("ts-backend/routes.ts");
    let rust_routes = root.join("rust-service/src/routes.rs");
    let rust_post_routes = root.join("rust-service/src/post_routes.rs");
    let rust_client = root.join("rust-service/src/client.rs");
    let dotnet_routes = root.join("dotnet-service/Routes/Orders.cs");
    let dotnet_client = root.join("dotnet-service/Client.cs");
    let swift_routes = root.join("swift-service/Sources/Api/Routes/Items.swift");

    let has_edge = |from: &Path, to: &Path, kind: EdgeKind| {
        graph
            .dependencies_of_node(&NodeId::file(from))
            .is_some_and(|edges| {
                edges
                    .iter()
                    .any(|(target, edge_kind)| target.as_file() == Some(to) && *edge_kind == kind)
            })
    };

    assert!(has_edge(&ts_client, &rust_routes, EdgeKind::HttpCall));
    assert!(!has_edge(&ts_client, &rust_post_routes, EdgeKind::HttpCall));
    assert!(has_edge(&ts_post_client, &rust_post_routes, EdgeKind::HttpCall));
    assert!(!has_edge(&ts_post_client, &rust_routes, EdgeKind::HttpCall));
    assert!(has_edge(&ts_client, &dotnet_routes, EdgeKind::HttpCall));
    assert!(has_edge(&ts_client, &swift_routes, EdgeKind::HttpCall));
    assert!(has_edge(&rust_client, &ts_backend, EdgeKind::HttpCall));
    assert!(has_edge(&dotnet_client, &ts_backend, EdgeKind::HttpCall));
    assert!(has_edge(&ts_nav, &rust_routes, EdgeKind::RouteRef));
    assert!(has_edge(&ts_nav, &dotnet_routes, EdgeKind::RouteRef));

    let native_only_opts = GraphConfigOptions {
        rust_packages: vec!["rust-service".into()],
        route: crate::codebase::config::RouteOptions {
            backend_prefixes: vec!["/api/".into()],
            ..Default::default()
        },
        http_call: crate::codebase::config::HttpCallOptions {
            backend_prefixes: vec!["/api/".into()],
        },
        ..Default::default()
    };
    assert!(has_native_http_routes(&native_only_opts));
    assert!(route_ref_facts_configured(&native_only_opts));
    assert!(http_facts_configured(&native_only_opts));
}
