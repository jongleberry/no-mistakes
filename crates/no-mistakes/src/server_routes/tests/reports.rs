use super::*;

#[test]
fn stored_client_calls_match_braced_and_literal_server_routes() {
    let root = PathBuf::from("/repo");
    let server = root.join("server.ts");
    let client = root.join("client.dart");
    let route_site = |raw_path: &str| RouteSite {
        file: server.clone(),
        line: 1,
        binding: String::new(),
        method: "*".to_string(),
        raw_path: raw_path.to_string(),
        path: raw_path.to_string(),
        query_params: Vec::new(),
        framework: Framework::Heuristic,
        implicit_head: false,
    };
    let routes = vec![route_site("/users/{id}"), route_site("/health")];
    let mut facts = FileFactsMap::from_iter([
        (
            server,
            FileFacts {
                routes,
                ..Default::default()
            },
        ),
        (
            client,
            FileFacts {
                client_calls: vec!["/users/42".to_string(), "/health".to_string()],
                ..Default::default()
            },
        ),
    ]);
    let tsconfig = crate::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        paths: Vec::new(),
        base_url: None,
    };
    let resolver = crate::codebase::ts_resolver::ImportResolver::new(&tsconfig);
    let report = graph::build_report_with_resolver(&root, &mut facts, None, &resolver);
    assert!(report.edges.contains(&Edge {
        calls: Vec::new(),
        from: "client.dart".to_string(),
        to: "/users/{id}".to_string(),
        kind: EdgeKind::ClientCall,
    }));
    assert!(report.edges.contains(&Edge {
        calls: Vec::new(),
        from: "client.dart".to_string(),
        to: "/health".to_string(),
        kind: EdgeKind::ClientCall,
    }));
}

#[test]
fn msw_handlers_leave_shadowed_router_visible() {
    let report = analyze_project(&fixture("msw-handlers"), None, &[]).unwrap();
    let mut paths: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["/direct", "/live", "/nested"]);
}
