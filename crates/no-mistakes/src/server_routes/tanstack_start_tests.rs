// no-mistakes-disable-file test-correspondence: exercises TanStack Start server routes end-to-end through server_routes::analyze_project
use super::{analyze_project, Framework};
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/server-routes/tanstack-start")
}

#[test]
fn tanstack_start_extracts_handlers_and_matches_client_edges() {
    let report = analyze_project(&fixture_root(), None, &[]).unwrap();
    let routes: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.method.as_str(), r.route.as_str(), r.framework))
        .collect();
    for expected in [
        ("get", "/api/health", Framework::TanstackStart),
        ("post", "/api/health", Framework::TanstackStart),
        ("options", "/api/health", Framework::TanstackStart),
        ("get", "/api/auth/**", Framework::TanstackStart),
        ("post", "/api/auth/**", Framework::TanstackStart),
        ("get", "/api/items/*", Framework::TanstackStart),
        ("delete", "/api/items/*", Framework::TanstackStart),
        ("all", "/.well-known/**", Framework::TanstackStart),
        ("put", "/api/legacy", Framework::TanstackStart),
        ("get", "/api/const-path", Framework::TanstackStart),
        ("post", "/api/fn-expr", Framework::TanstackStart),
        ("patch", "/api/chained", Framework::TanstackStart),
        ("post", "/api/login", Framework::TanstackStart),
        ("get", "/posts/*/export", Framework::TanstackStart),
        ("get", "/*/api/items", Framework::TanstackStart),
        ("get", "/files/<str:name>.json", Framework::TanstackStart),
        ("get", "/user-<str:id>", Framework::TanstackStart),
        ("get", "/$/literal", Framework::TanstackStart),
        ("get", "/api/const-opts", Framework::TanstackStart),
        ("delete", "/api/const-opts", Framework::TanstackStart),
    ] {
        assert!(
            routes.contains(&expected),
            "missing route {expected:?}; got {routes:?}"
        );
    }
    assert!(
        !routes
            .iter()
            .any(|(_, path, _)| *path == "/about" || *path == "/api/shadowed"),
        "unexpected route in {routes:?}"
    );
    let optional = report
        .routes
        .iter()
        .find(|r| r.route == "/*/api/items")
        .unwrap();
    assert_eq!(optional.matching_paths, vec!["/:locale?/api/items"]);
    let expected_dynamic = report
        .routes
        .iter()
        .filter(|r| r.route.contains('*') || r.route.contains('<'))
        .count();
    assert_eq!(report.summary.dynamic_routes, expected_dynamic);
    assert!(
        report.summary.dynamic_routes
            > report
                .routes
                .iter()
                .filter(|r| r.route.contains('*'))
                .count(),
        "affixed parameter routes must count toward summary.dynamic_routes"
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.file.ends_with("edge-cases.ts")
                && d.message
                    .contains("Unanalyzable TanStack Start server route handlers")),
        "missing dynamic handlers diagnostic: {:?}",
        report.diagnostics
    );

    let client_edges: Vec<_> = report
        .edges
        .iter()
        .filter(|e| e.from.ends_with("src/client.ts"))
        .map(|e| e.to.as_str())
        .collect();
    for expected in [
        "/api/health",
        "/api/auth/**",
        "/api/items/*",
        "/.well-known/**",
    ] {
        assert!(
            client_edges.contains(&expected),
            "missing client edge {expected}; got {client_edges:?}"
        );
    }
}

#[test]
fn tanstack_start_handler_contracts() {
    let root = fixture_root().with_file_name("tanstack-contracts");
    let report = analyze_project(&root, None, &[]).unwrap();
    let contracts = super::analyze_contracts(&root, None, &report, &[]).unwrap();
    for (path, key) in [
        ("/api/query", "page"),
        ("/api/search", "term"),
        ("/api/wrapped", "filter"),
    ] {
        assert!(
            contracts.client_refs.iter().any(|client| {
                client.matched_route.as_deref() == Some(path) && client.query_params == [key]
            }),
            "{contracts:?}"
        );
    }
    assert!(contracts.mismatches.is_empty(), "{contracts:?}");
}

#[test]
fn tanstack_start_warnings_name_the_route_file() {
    let report = analyze_project(&fixture_root(), None, &[]).unwrap();
    let warnings: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.message.starts_with("Unanalyzable TanStack Start"))
        .collect();
    assert!(!warnings.is_empty(), "{:?}", report.diagnostics);
    for warning in warnings {
        assert!(warning.affected_files.contains(&warning.file));
    }
}

#[test]
fn tanstack_start_server_edges_apply_playwright_base_url() {
    let root = fixture_root().with_file_name("tanstack-start-playwright-base-url");
    let report = analyze_project(&root, None, &[]).unwrap();
    let contexts: Vec<_> = report
        .edges
        .iter()
        .filter(|e| e.kind == super::EdgeKind::ClientCall && e.from == "e2e/contexts.ts")
        .map(|e| e.to.as_str())
        .collect();
    assert_eq!(contexts, ["/api/prefixed"]);
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.file == "e2e/contexts.ts"
            && d.line == 10
            && d.message.contains("Playwright request")));
    let edges: Vec<_> = report
        .edges
        .iter()
        .filter(|e| e.kind == super::EdgeKind::ClientCall && e.from == "e2e/api-helper.ts")
        .map(|e| e.to.as_str())
        .collect();
    for expected in [
        "/v1/api/items/*",
        "/v1/api/health",
        "/v1/api/legacy",
        "/v1/api/proto-tpl/*",
        "/v1/api/prefixed",
    ] {
        assert!(
            edges.contains(&expected),
            "missing client edge {expected}; got {edges:?}"
        );
    }
    assert!(
        !edges.contains(&"/api/prefixed"),
        "baseURL path prefix must be preserved: {edges:?}"
    );
    assert!(
        !edges.contains(&"/v1/api/external"),
        "other-origin absolute URL must not link: {edges:?}"
    );
}

#[test]
fn python_converter_keeps_original_dynamic_count() {
    let root = fixture_root().with_file_name("python-converter");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(
        report
            .routes
            .iter()
            .any(|r| r.route == "/files/<path:name>" && !r.is_project_http_pattern(&r.route)),
        "{report:?}"
    );
    assert_eq!(report.summary.dynamic_routes, 0);
}

#[test]
fn server_edges_report_context_calls_without_project_origin() {
    let root = fixture_root().with_file_name("tanstack-start-no-origin");
    let report = analyze_project(&root, None, &[]).unwrap();
    let warnings: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.file == "e2e/context.spec.ts" && d.message.contains("Playwright request"))
        .map(|d| d.line)
        .collect();
    assert_eq!(warnings, [5, 6, 7], "{:?}", report.diagnostics);
    assert!(report
        .edges
        .iter()
        .any(|e| e.from == "e2e/context.spec.ts" && e.to == "/api/items/*"));
    assert!(!report
        .edges
        .iter()
        .any(|e| e.from == "e2e/unrelated.spec.ts"));
    assert!(report.edges.iter().any(|edge| {
        edge.kind == super::EdgeKind::ClientCall
            && edge.from == "e2e/namespace.spec.ts"
            && edge.to == "/api/items/*"
    }));
}
