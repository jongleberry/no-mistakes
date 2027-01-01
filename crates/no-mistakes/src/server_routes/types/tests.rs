use super::{EdgeKind, Framework, ServerRoute};

#[test]
fn server_route_edge_kind_display_matches_serialized_kebab_names() {
    assert_eq!(EdgeKind::ServerRoute.to_string(), "server-route");
    assert_eq!(EdgeKind::ClientCall.to_string(), "client-call");
    assert_eq!(
        serde_json::to_value(EdgeKind::ServerRoute).unwrap(),
        serde_json::json!("server-route")
    );
    assert_eq!(
        serde_json::to_value(EdgeKind::ClientCall).unwrap(),
        serde_json::json!("client-call")
    );
}

#[test]
fn client_matching_patterns_preserve_optional_and_catchall_modifiers() {
    let route = |normalized: &str, raw_path: &str, matching_paths: Vec<&str>| ServerRoute {
        file: "server.ts".to_string(),
        line: 1,
        method: "get".to_string(),
        route: normalized.to_string(),
        raw_path: raw_path.to_string(),
        query_params: Vec::new(),
        framework: Framework::Express,
        matching_paths: matching_paths.into_iter().map(str::to_string).collect(),
        implicit_head: false,
    };
    let patterns = |server_route: &ServerRoute| -> Vec<String> {
        server_route.client_matching_patterns().collect()
    };
    assert_eq!(
        patterns(&route("/api/users/*", "/api/users/:id", vec![])),
        vec!["/api/users/:id"]
    );
    assert_eq!(
        patterns(&route("/files/*", "/files/:path*", vec![])),
        vec!["/files/:path*"]
    );
    assert_eq!(
        patterns(&route("/files/*", "/files/:path+", vec![])),
        vec!["/files/:path+"]
    );
    assert_eq!(
        patterns(&route(
            "/api/users/*",
            "/api/users/:id",
            vec!["/api/users/:id?"]
        )),
        vec!["/api/users/:id?"]
    );
    assert_eq!(
        patterns(&route("/files/*", "/files/:filename{.+\\.png}", vec![])),
        vec!["/files/*"]
    );
    assert_eq!(patterns(&route("/*", "/:slug{[a-z]+}", vec![])), vec!["/*"]);
    assert_eq!(
        patterns(&route("/users/*/posts", "/users/:id{[0-9]+}/posts", vec![])),
        vec!["/users/:id{[0-9]+}/posts"]
    );
    let optional_regex = patterns(&route(
        "/items/*",
        "/items/:id",
        vec!["/items/:id{[0-9]+}?"],
    ));
    assert_eq!(optional_regex, vec!["/items/:id{[0-9]+}?"]);
    assert!(no_mistakes_ts_analysis::ts_routes::matcher::matches_any(
        "/items",
        &optional_regex
    ));
    assert!(no_mistakes_ts_analysis::ts_routes::matcher::matches_any(
        "/items/42",
        &optional_regex
    ));
    assert!(!no_mistakes_ts_analysis::ts_routes::matcher::matches_any(
        "/items/42/history",
        &optional_regex
    ));
}

#[test]
fn affixed_patterns_and_head_on_get_flags_are_preserved() {
    let make = |framework: Framework, raw_path: &str| ServerRoute {
        file: "server.ts".to_string(),
        line: 1,
        method: "get".to_string(),
        route: raw_path.to_string(),
        raw_path: raw_path.to_string(),
        query_params: Vec::new(),
        framework,
        matching_paths: Vec::new(),
        implicit_head: false,
    };
    let affixed = make(Framework::Express, "/api/docs/prefixed/v-:name.md");
    assert!(affixed.has_affixed_parameter(&affixed.raw_path));
    assert!(affixed.is_project_http_pattern(&affixed.raw_path));
    assert!(affixed.serves_head_for_get());

    let regex_affixed = make(Framework::Express, "/items/:id{[0-9]+}.md");
    assert_eq!(
        regex_affixed.client_matching_patterns().collect::<Vec<_>>(),
        vec!["/items/:id{[0-9]+}.md"]
    );
    assert!(make(Framework::KoaRouter, "/items").serves_head_for_get());
    assert!(make(Framework::Nestjs, "/items").serves_head_for_get());
    assert!(make(Framework::Bun, "/items").serves_head_for_get());
    assert!(make(Framework::Nextjs, "/items").serves_head_for_get());
    assert!(make(Framework::TanstackStart, "/items").serves_head_for_get());
}
