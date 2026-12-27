use super::analyze_project;
use crate::server_routes::tests::{fixture, root_fixture};

#[test]
fn express_static_paths_barrels_and_factories_share_mounted_edges() {
    let root = root_fixture("express-static");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut routes: Vec<_> = report.routes.iter().map(|r| r.raw_path.as_str()).collect();
    routes.sort_unstable();
    assert_eq!(
        routes,
        [
            "/admin/panel",
            "/api/users",
            "/archive/static",
            "/direct/panel",
            "/library/books",
            "/members/list",
            "/v1/local",
            "/v1/static",
            "/v1/users/:id",
        ]
    );
    for route in &report.routes {
        assert!(report
            .edges
            .iter()
            .any(|edge| edge.from == route.file && edge.to == route.route));
    }
    let contracts = crate::server_routes::analyze_contracts(&root, None, &report, &[]).unwrap();
    let matched: Vec<_> = contracts
        .client_refs
        .iter()
        .filter_map(|client| client.matched_route.as_deref())
        .collect();
    for expected in [
        "/v1/users/*",
        "/admin/panel",
        "/api/users",
        "/library/books",
    ] {
        assert!(matched.contains(&expected), "{matched:?}");
    }
    let warnings: Vec<_> = report
        .diagnostics
        .iter()
        .map(|d| (d.line, d.message.as_str()))
        .collect();
    assert_eq!(
        warnings,
        [
            (25, "Cannot resolve Express route path"),
            (26, "Cannot resolve Express child router"),
            (29, "Cannot resolve Express mount prefix"),
            (35, "Cannot resolve Express child router"),
            (47, "Cannot resolve Express child router"),
            (48, "Cannot resolve Express route path"),
            (54, "Cannot resolve Express mount prefix"),
            (56, "Cannot resolve Express mount prefix"),
        ]
    );
}

#[test]
fn express_controls_preserve_middleware_and_router_bindings() {
    let root = root_fixture("express-controls");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let mut routes: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    routes.sort_unstable();
    assert_eq!(
        routes,
        [
            "/api/goods",
            "/factory/item",
            "/one",
            "/outer/api/detail",
            "/shop/orders",
            "/two",
            "/users"
        ]
    );

    let path = root.join("routes/factory.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    assert!(crate::ast::with_program(&path, &source, |program, _| {
        crate::server_routes::has_server_route_shape_from_program(&path, &source, program)
    })
    .unwrap());
}

#[test]
fn hono_use_resolves_imported_literal_with_and_without_file_filter() {
    for case in ["hono-use-path", "hono-namespace-factory"] {
        assert_users_path(case);
    }
}

fn assert_users_path(case: &str) {
    let root = fixture(case);
    for filters in [vec![], vec!["app.ts".into()]] {
        let report = analyze_project(&root, None, &filters).unwrap();
        assert!(report.diagnostics.is_empty());
        assert_eq!(report.routes.len(), 1);
        let route = &report.routes[0];
        assert_eq!(route.method, "all");
        assert_eq!(route.route, "/users");
        assert_eq!(route.raw_path, "/users");
    }
}

#[test]
fn hono_use_distinguishes_reexported_paths_dynamic_paths_and_middleware() {
    let root = fixture("hono-use-factories");
    for filters in [vec![], vec!["app.ts".into()]] {
        let report = analyze_project(&root, None, &filters).unwrap();
        let mut routes: Vec<_> = report
            .routes
            .iter()
            .map(|r| (r.line, r.method.as_str(), r.route.as_str()))
            .collect();
        routes.sort_unstable();
        assert_eq!(
            routes,
            [
                (8, "all", "/api/users"),
                (8, "get", "/api/users"),
                (10, "all", "/api/*"),
                (11, "all", "/api/*"),
                (12, "all", "/api/*"),
                (13, "put", "/api/selected"),
            ]
        );
        assert_eq!(report.diagnostics.len(), 1);
        let warning = &report.diagnostics[0];
        assert_eq!(warning.file, "app.ts");
        assert_eq!(warning.line, 9);
        assert_eq!(warning.message, "Cannot resolve Hono route path");
    }
}

#[test]
fn hono_use_namespace_builders_and_reassigned_exports() {
    let root = fixture("hono-use-builders");
    for filters in [vec![], vec!["app.ts".into()]] {
        let report = analyze_project(&root, None, &filters).unwrap();
        let mut routes: Vec<_> = report
            .routes
            .iter()
            .map(|r| (r.line, r.method.as_str(), r.route.as_str()))
            .collect();
        routes.sort_unstable();
        assert_eq!(
            routes,
            [
                (6, "all", "/grove"),
                (9, "all", "/*"),
                (10, "all", "/users"),
                (11, "all", "/factory"),
                (13, "all", "/users"),
                (14, "all", "/factory"),
                (17, "all", "/*"),
                (18, "all", "/*"),
                (27, "all", "/exported"),
                (29, "all", "/*"),
                (30, "all", "/fixed"),
                (31, "all", "/checked"),
                (33, "all", "/users"),
                (35, "all", "/*"),
                (36, "all", "/*"),
                (37, "all", "/*"),
                (38, "all", "/fixed"),
                (39, "all", "/*"),
            ]
        );
        let warnings: Vec<_> = report
            .diagnostics
            .iter()
            .map(|d| (d.line, d.message.as_str()))
            .collect();
        assert_eq!(
            warnings,
            [
                (7, "Cannot resolve Hono route path"),
                (8, "Cannot resolve Hono route path"),
                (12, "Cannot resolve Hono route path"),
                (15, "Cannot resolve Hono route path"),
                (16, "Cannot resolve Hono route path"),
                (19, "Cannot resolve Hono route path"),
                (20, "Cannot resolve Hono route path"),
                (28, "Cannot resolve Hono route path"),
                (32, "Cannot resolve Hono route path"),
                (34, "Cannot resolve Hono route path"),
                (42, "Cannot resolve Hono route path"),
            ]
        );
    }
}

#[test]
fn hono_uninitialized_var_preserves_hoisted_middleware_until_assignment() {
    let root = fixture("hono-hoisted-var");
    let report = analyze_project(&root, None, &[]).unwrap();
    let routes: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.line, r.method.as_str(), r.route.as_str()))
        .collect();
    assert_eq!(routes, [(7, "all", "/*"), (15, "all", "/*")]);
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].line, 9);
    assert_eq!(
        report.diagnostics[0].message,
        "Cannot resolve Hono route path"
    );
}

#[test]
fn express_bootstraps_and_pathless_middleware_keep_main_routes() {
    let root = root_fixture("express-app");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let routes: Vec<_> = report.routes.iter().map(|r| r.raw_path.as_str()).collect();
    assert_eq!(
        routes,
        [
            "/accounts",
            "/health",
            "/api/users",
            "/ready",
            "/live",
            "/events",
            "/secure",
            "/settings",
            "/profile",
            "/members",
            "/status",
            "/version",
            "/admin",
        ]
    );
    let contracts = crate::server_routes::analyze_contracts(&root, None, &report, &[]).unwrap();
    assert_eq!(
        contracts.client_refs[0].matched_route.as_deref(),
        Some("/version")
    );
}

#[test]
fn express_use_requires_path_evidence_before_suppressing_routes() {
    let root = root_fixture("express-use");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let routes: Vec<_> = report.routes.iter().map(|r| r.raw_path.as_str()).collect();
    assert_eq!(
        routes,
        [
            "/accounts",
            "/users",
            "/events",
            "/sessions",
            "/settings",
            "/reports",
            "/billing",
            "/storage",
            "/logs",
            "/alerts",
            "/history",
            "/imported"
        ]
    );
}

#[test]
fn express_ambiguous_middleware_and_identifiable_factory_results() {
    let root = root_fixture("express-ambiguous");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let routes: Vec<_> = report.routes.iter().map(|r| r.raw_path.as_str()).collect();
    assert_eq!(
        routes,
        [
            "/config",
            "/computed",
            "/env",
            "/external",
            "/api/existing",
            "/api/saved",
            "/api/anonymous"
        ]
    );
}
