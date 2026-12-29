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
                (45, "all", "/*"),
                (46, "all", "/*"),
                (47, "all", "/*"),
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
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].line, 14);
    assert_eq!(
        report.diagnostics[0].message,
        "Cannot resolve Express mount prefix"
    );
    let routes: Vec<_> = report.routes.iter().map(|r| r.raw_path.as_str()).collect();
    assert_eq!(
        routes,
        [
            "/config",
            "/computed",
            "/external",
            "/api/existing",
            "/api/saved",
            "/api/anonymous"
        ]
    );
}

#[test]
fn inline_commonjs_router_warns_when_a_wrapper_forwards_to_another_module() {
    for case in [
        "inline-pattern-array-args",
        "inline-pattern-array-both",
        "inline-pattern-assign-args",
        "inline-pattern-assign-pair",
        "inline-pattern-error",
        "inline-pattern-handler-args",
        "inline-pattern-handler-pair",
        "inline-pattern-loop-args",
        "inline-pattern-loop-pair",
        "inline-pattern-object-pair",
        "inline-pattern-rest-args",
        "inline-pattern-rest-tail",
        "inline-spread-list",
        "inline-rewrite",
        "inline-carrier-array",
        "inline-carrier-object",
        "inline-helper-reverse",
        "inline-helper-response",
        "inline-assign-pair",
        "inline-partial",
        "inline-forward",
        "inline-cjs-barrel",
        "inline-barrel",
        "inline-function-write",
        "inline-conditional-write",
        "inline-destructured",
        "inline-arguments",
        "inline-apply-arguments",
        "inline-apply",
        "inline-call",
        "inline-bind",
        "inline-named-callback",
        "inline-arrow-closure",
        "inline-closure",
        "inline-callback",
        "inline-promise",
        "inline-executor",
        "inline-nested-executor",
        "inline-object",
        "inline-array",
        "inline-class",
        "inline-getter",
        "inline-returned",
        "inline-assigned",
        "inline-exported",
        "inline-default",
        "inline-async",
        "inline-generator",
        "inline-tagged",
        "inline-tag-pair",
        "inline-constructor",
        "inline-let",
        "inline-var",
        "inline-body",
        "inline-bound",
        "inline-import",
        "inline-require-factory",
        "inline-import-factory",
        "inline-property",
        "inline-shadow",
        "inline-helper-arrow",
        "inline-helper-expression",
        "inline-helper-declaration",
        "inline-helper-nested",
        "inline-helper-rest",
        "inline-helper-chain",
        "inline-helper-recursive",
    ] {
        let root = fixture(case);
        let all = analyze_project(&root, None, &[]).unwrap();
        assert_eq!(all.routes.len(), 1, "{case}");
        assert_eq!(all.routes[0].route, "/bolts");
        assert_eq!(all.diagnostics.len(), 1, "{case}");
        let warning = &all.diagnostics[0];
        assert_eq!(warning.file, "shop.js");
        assert_eq!(warning.line, 3);
        assert_eq!(warning.message, "Cannot resolve CommonJS router export");
        for file in ["shop.js", "wrap.js", "goods.js"] {
            let selected = analyze_project(&root, None, &[file.into()]).unwrap();
            assert_eq!(selected.diagnostics, all.diagnostics, "{case} {file}");
            if file == "goods.js" {
                assert_eq!(selected.routes, all.routes);
            } else {
                assert!(selected.routes.is_empty());
            }
        }
    }
}

#[test]
fn inline_commonjs_router_skips_middleware_that_answers_or_calls_next() {
    for case in [
        "inline-next",
        "inline-var-next",
        "inline-pattern-array-req",
        "inline-pattern-assign-req",
        "inline-pattern-default-req",
        "inline-pattern-handler-body",
        "inline-pattern-handler-req",
        "inline-pattern-handler-res",
        "inline-pattern-helper-body",
        "inline-pattern-helper-req",
        "inline-pattern-helper-res",
        "inline-pattern-helper-url",
        "inline-pattern-loop-req",
        "inline-pattern-nested-args",
        "inline-pattern-nested-req",
        "inline-pattern-object-req",
        "inline-pattern-object-res",
        "inline-pattern-rename-req",
        "inline-pattern-rest-req",
        "inline-denied",
        "inline-caught",
        "inline-promise-auth",
        "inline-message",
        "inline-body-auth",
        "inline-jwt",
        "inline-http-error",
        "inline-id-tag",
        "inline-methods",
        "inline-one-side",
        "inline-helper-fields",
        "inline-logging",
        "inline-controls",
        "inline-helper-next",
        "inline-helper-inner",
        "inline-helper-answer",
    ] {
        let root = fixture(case);
        for filters in [vec![], vec!["goods.js".into()]] {
            let report = analyze_project(&root, None, &filters).unwrap();
            assert!(report.diagnostics.is_empty(), "{case}");
            assert_eq!(report.routes.len(), 1);
            assert_eq!(report.routes[0].route, "/market/bolts");
        }
    }
}

#[test]
fn inline_commonjs_router_tracks_both_possible_children_of_a_wrapper() {
    for case in ["inline-choice", "inline-write-choice"] {
        let root = fixture(case);
        let all = analyze_project(&root, None, &[]).unwrap();
        assert_eq!(all.routes.len(), 2);
        assert_eq!(all.diagnostics.len(), 1);
        assert_eq!(
            all.diagnostics[0].message,
            "Cannot resolve CommonJS router export"
        );
        for (file, path) in [("goods.js", "/bolts"), ("other.js", "/tools")] {
            let selected = analyze_project(&root, None, &[file.into()]).unwrap();
            assert_eq!(selected.routes.len(), 1);
            assert_eq!(selected.routes[0].route, path);
            assert_eq!(selected.diagnostics, all.diagnostics);
        }
    }
}

#[test]
fn inline_commonjs_router_warns_without_guessing_an_unknown_target() {
    for (case, wrapper) in [
        ("inline-unknown-h", "wrap.js"),
        ("inline-unknown", "wrap.js"),
        ("inline-helper-cycle", "wrap.js"),
        ("inline-helper-unavailable", "wrap.ts"),
    ] {
        let root = fixture(case);
        for filters in [vec![], vec!["shop.js".into()], vec![wrapper.into()]] {
            let report = analyze_project(&root, None, &filters).unwrap();
            assert_eq!(report.diagnostics.len(), 1, "{case} {filters:?}");
            assert_eq!(
                report.diagnostics[0].message,
                "Cannot resolve CommonJS router export"
            );
        }
        let filtered = analyze_project(&root, None, &["goods.js".into()]).unwrap();
        assert_eq!(filtered.diagnostics.len(), 1, "{case}");
        assert_eq!(filtered.routes[0].route, "/bolts");
    }
}

#[test]
fn hono_default_builders_use_module_bindings() {
    let root = fixture("hono-default-builders");
    let report = analyze_project(&root, None, &[]).unwrap();
    let routes: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.line, r.route.as_str()))
        .collect();
    assert_eq!(routes, [(8, "/users"), (9, "/control")]);
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].line, 7);
    assert_eq!(
        report.diagnostics[0].message,
        "Cannot resolve Hono route path"
    );
}
