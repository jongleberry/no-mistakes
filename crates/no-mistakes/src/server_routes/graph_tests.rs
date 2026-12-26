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
