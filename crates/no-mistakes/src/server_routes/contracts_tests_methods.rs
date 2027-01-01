#[test]
fn analyze_contracts_matches_same_path_routes_by_fetch_method() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/server-contracts/mismatch/fixture",
    );
    let route_report = ProjectReport {
        summary: Default::default(),
        routes: vec![
            ServerRoute {
                file: "server.ts".to_string(),
                line: 1,
                method: "GET".to_string(),
                route: "/api/users".to_string(),
                raw_path: "/api/users".to_string(),
                query_params: vec!["sort".to_string()],
                framework: crate::server_routes::types::Framework::Express,
                matching_paths: Vec::new(),
                implicit_head: false,
            },
            ServerRoute {
                file: "server.ts".to_string(),
                line: 2,
                method: "POST".to_string(),
                route: "/api/users".to_string(),
                raw_path: "/api/users".to_string(),
                query_params: vec!["include".to_string()],
                framework: crate::server_routes::types::Framework::Express,
                matching_paths: Vec::new(),
                implicit_head: false,
            },
        ],
        edges: Vec::new(),
        diagnostics: Vec::new(),
    };

    let report = analyze_contracts(&root, None, &route_report, &[]).unwrap();

    let mismatch = report
        .mismatches
        .iter()
        .find(|mismatch| mismatch.missing_params == vec!["sort"])
        .expect("POST fetch should be compared to POST route");
    assert_eq!(mismatch.matched_route, "/api/users");
}

#[test]
fn analyze_contracts_applies_filters_to_client_scan() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/server-contracts/mismatch/fixture",
    );
    let route_report = ProjectReport {
        summary: Default::default(),
        routes: vec![ServerRoute {
            file: "server.ts".to_string(),
            line: 1,
            method: "GET".to_string(),
            route: "/api/users".to_string(),
            raw_path: "/api/users".to_string(),
            query_params: vec!["include".to_string(), "sort".to_string()],
            framework: crate::server_routes::types::Framework::Express,
            matching_paths: Vec::new(),
            implicit_head: false,
        }],
        edges: Vec::new(),
        diagnostics: Vec::new(),
    };

    let report = analyze_contracts(&root, None, &route_report, &["links.ts".to_string()]).unwrap();

    assert!(report.client_refs.is_empty());
    assert!(report.mismatches.is_empty());
}

#[test]
fn matching_route_handles_implicit_head_and_prefers_explicit_head() {
    let make = |file: &str, method: &str, path: &str, implicit_head: bool| ServerRoute {
        file: file.to_string(),
        line: 1,
        method: method.to_string(),
        route: path.to_string(),
        raw_path: path.to_string(),
        query_params: Vec::new(),
        framework: crate::server_routes::types::Framework::Nextjs,
        matching_paths: Vec::new(),
        implicit_head,
    };
    let get_robots = make("app/robots.ts", "get", "/robots.txt", true);
    let get_health = make("server/health-get.ts", "get", "/health", true);
    let head_health = make("server/health-head.ts", "head", "/health", false);
    let patterns = vec![
        (&get_robots, "/robots.txt".to_string()),
        (&get_health, "/health".to_string()),
        (&head_health, "/health".to_string()),
    ];
    assert_eq!(
        matching_route(&patterns, "/robots.txt", "HEAD").map(|r| r.file.as_str()),
        Some("app/robots.ts")
    );
    assert_eq!(
        matching_route(&patterns, "/health", "HEAD").map(|r| r.file.as_str()),
        Some("server/health-head.ts")
    );
}
