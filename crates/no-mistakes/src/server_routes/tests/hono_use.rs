use super::{analyze_project, fixture};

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
