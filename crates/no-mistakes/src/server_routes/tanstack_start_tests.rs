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
