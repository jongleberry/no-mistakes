use super::analyze_project;
use crate::server_routes::tests::fixture;

#[test]
fn hono_books_keeps_middleware_and_uncertain_calls_but_stops_at_path_builders() {
    let root = fixture("hono-books");
    let report = analyze_project(&root, None, &[]).unwrap();
    let routes: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.line, r.method.as_str(), r.route.as_str()))
        .collect();
    assert_eq!(
        routes,
        [
            (12, "get", "/books"),
            (12, "patch", "/books"),
            (12, "post", "/books"),
            (13, "delete", "/books"),
            (13, "put", "/books"),
            (14, "get", "/books"),
            (14, "post", "/books"),
            (15, "options", "/books"),
            (16, "patch", "/shelf"),
            (16, "post", "/shelf"),
            (17, "delete", "/shelf"),
            (17, "put", "/shelf"),
            (19, "get", "/known"),
            (21, "get", "/local"),
            (23, "get", "/shadow"),
            (23, "post", "/shadow"),
            (23, "put", "/shadow"),
            (26, "get", "/other"),
            (26, "patch", "/other"),
            (26, "post", "/other"),
            (28, "get", "/saved"),
            (28, "post", "/saved"),
        ]
    );
    let warnings: Vec<_> = report
        .diagnostics
        .iter()
        .map(|d| {
            assert_eq!(d.message, "Cannot resolve Hono route path");
            d.line
        })
        .collect();
    assert_eq!(warnings, [16, 17, 18, 19, 21, 23, 26]);
    let filtered = analyze_project(&root, None, &["app.ts".into()]).unwrap();
    assert_eq!(report.routes, filtered.routes);
    assert_eq!(report.diagnostics, filtered.diagnostics);
}

#[test]
fn hono_willow_indexes_imports_once_across_local_and_repeated_mounts() {
    let prepared = super::prepare_analysis(&fixture("hono-willow"), None).unwrap();
    let facts = prepared
        .source_files
        .iter()
        .filter_map(|path| {
            let file = prepared.facts.get(path)?.server_routes.as_ref()?;
            Some((path.clone(), file.clone()))
        })
        .collect();
    let mut imports = crate::server_routes::hono_imports::ImportIndex::default();
    let mounts =
        crate::server_routes::mounts::test_support::resolve_with_index(&facts, &mut imports);
    // Four imports in app.ts, two in router.ts and one each in users.ts
    // and leaf.ts. Both mounts of the same router share the export lookups.
    assert_eq!(imports.indexed_bindings, 8);
    assert_eq!(mounts.iter().filter(|m| m.parent == "router").count(), 1);
}

#[test]
fn hono_use_resolves_imported_literal_with_and_without_file_filter() {
    let root = fixture("hono-use-path");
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
        assert_eq!(routes, [(6, "all", "/grove"), (9, "all", "/*")]);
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
            ]
        );
    }
}

#[test]
fn fastify_autoload_mounts_only_the_public_path() {
    let report = analyze_project(&fixture("fastify-autoload"), None, &[]).unwrap();
    assert!(report.diagnostics.is_empty());
    assert_eq!(report.routes.len(), 2);
    assert!(report.routes.iter().any(|r| r.route == "/hours"));
    assert!(report
        .edges
        .iter()
        .any(|e| e.from == "routes/harbor/index.ts" && e.to == "/harbor/boats"));
    assert!(!report.edges.iter().any(|e| e.to == "/boats"));
}

#[test]
fn fastify_autoload_options_keep_static_siblings_and_warn_on_callbacks() {
    let report = analyze_project(&fixture("fastify-options"), None, &[]).unwrap();
    assert_eq!(report.diagnostics.len(), 4);
    assert_eq!(report.diagnostics[0].line, 6);
    assert!(report.diagnostics[0]
        .message
        .contains("Fastify autoload prefix"));
    let mut paths: Vec<_> = report.routes.iter().map(|r| r.raw_path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "/departures",
            "/hours",
            "/public/schedule",
            "/v1/boats/:id/owner",
            "/v1/legacy/status",
            "/v1/staff/roster"
        ]
    );
}

#[test]
fn fastify_autoload_commonjs_uses_plugin_config_and_mixed_params() {
    let report = analyze_project(&fixture("fastify-commonjs"), None, &[]).unwrap();
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].line, 5);
    let mut paths: Vec<_> = report.routes.iter().map(|r| r.raw_path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["/library/books/list", "/shelf:id/items"]);
}

#[test]
fn fastify_autoload_file_filter_retains_registration() {
    let report =
        analyze_project(&fixture("fastify-autoload"), None, &["routes/**".into()]).unwrap();
    assert_eq!(report.routes.len(), 1);
    assert_eq!(report.routes[0].route, "/harbor/boats");
}

#[test]
fn fastify_autoload_unknown_directory_preserves_the_host() {
    let report = analyze_project(&fixture("fastify-dynamic"), None, &[]).unwrap();
    assert_eq!(report.diagnostics.len(), 2);
    assert_eq!(report.diagnostics[0].line, 4);
    assert_eq!(report.routes.len(), 1);
    assert_eq!(report.routes[0].route, "/health");
}

#[test]
fn fastify_autoload_composes_scopes_and_ignores_index_siblings() {
    let report = analyze_project(&fixture("fastify-nested"), None, &[]).unwrap();
    let mut paths: Vec<_> = report.routes.iter().map(|r| r.raw_path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "/v1/harbor/staff/boats",
            "/v1/marina/billing/prices",
            "/v1/pier/fees"
        ]
    );
    assert!(report.diagnostics.iter().any(|d| d.line == 9));
    let filtered = analyze_project(&fixture("fastify-nested"), None, &["fees/**".into()]).unwrap();
    assert_eq!(filtered.routes.len(), 1);
    assert_eq!(filtered.routes[0].route, "/v1/marina/billing/prices");
}
