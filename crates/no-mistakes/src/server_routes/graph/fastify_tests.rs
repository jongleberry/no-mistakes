use super::analyze_project;
use crate::server_routes::tests::fixture;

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
            "/api-v1/status",
            "/departures",
            "/health",
            "/hours",
            "/public/schedule",
            "/v1/boats/:id/owner",
            "/v1/legacy/status",
            "/v1/people/members",
            "/v1/staff/roster",
            "/v1/team/list"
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
    assert_eq!(report.routes.len(), 2);
    assert!(report.routes.iter().any(|route| route.route == "/health"));
    assert!(report.routes.iter().any(|route| route.route == "/ready"));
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

#[test]
fn fastify_autoload_tracks_nested_receivers_and_uncertain_exports() {
    let report = analyze_project(&fixture("fastify-review"), None, &[]).unwrap();
    let mut paths: Vec<_> = report.routes.iter().map(|r| r.raw_path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "/common",
            "/harbor/alias",
            "/harbor/inner/boats",
            "/harbor/inner/extra",
            "/hours",
            "/named",
            "/port/port",
            "/wrapped"
        ]
    );
    let warning = report
        .diagnostics
        .iter()
        .find(|d| d.file == "app.ts")
        .unwrap();
    for file in [
        "computed/index",
        "config/index",
        "destructure/index",
        "harbor/boats",
        "reexport/index",
        "unknown/index",
    ] {
        assert!(
            warning
                .affected_files
                .contains(&format!("routes/{file}.ts")),
            "{file}"
        );
    }
}

#[test]
fn fastify_autoload_reports_loaded_index_siblings_and_keeps_index_evidence() {
    let root = fixture("fastify-loads");
    let report = analyze_project(&root, None, &[]).unwrap();
    let paths: Vec<_> = report.routes.iter().map(|r| r.raw_path.as_str()).collect();
    assert_eq!(paths, ["/hours", "/public/computed"]);
    assert!(report.diagnostics.iter().all(|d| d.file == "app.ts"));
    for name in ["boats", "ships", "ferries", "outside", "crew", "side"] {
        let file = format!("routes/harbor/{name}.js");
        for filters in [vec![], vec![file.clone()]] {
            let selected = analyze_project(&root, None, &filters).unwrap();
            assert!(
                selected
                    .diagnostics
                    .iter()
                    .any(|d| d.affected_files.contains(&file) && d.message.contains(&file)),
                "{file}: {:?}",
                selected.diagnostics
            );
            assert!(!selected.edges.iter().any(|e| e.from == file));
        }
    }
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.message.contains("routes/opaque/maybe.js")));
    let unused = analyze_project(&root, None, &["routes/harbor/unused.js".into()]).unwrap();
    assert!(unused.routes.is_empty());
    assert!(unused.diagnostics.is_empty());
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.affected_files.contains("routes/runtime/index.js")));
}

#[test]
fn fastify_register_selects_each_export_and_wrapper_scope() {
    for (variant, expected) in [
        (
            "plain",
            [
                "/admin",
                "/common",
                "/extra",
                "/forwarded",
                "/inline",
                "/loaded",
                "/local",
                "/staff",
                "/standard",
                "/star",
                "/wrapped",
            ],
        ),
        (
            "prefix",
            [
                "/load/loaded",
                "/p0/inline",
                "/p1/local",
                "/p2/standard",
                "/p3/admin",
                "/p4/staff",
                "/p5/common",
                "/p6/extra",
                "/p7/forwarded",
                "/p8/star",
                "/wrapped",
            ],
        ),
    ] {
        let root = fixture(&format!("fastify-exports-{variant}"));
        let report = analyze_project(&root, None, &[]).unwrap();
        let mut routes: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
        routes.sort_unstable();
        assert_eq!(routes, expected, "{variant}");
        assert_eq!(report.diagnostics.len(), 1, "{:?}", report.diagnostics);
        assert!(report.diagnostics[0].affected_files.contains("built.mjs"));
        let filtered = analyze_project(&root, None, &["implementation.mjs".into()]).unwrap();
        assert_eq!(filtered.routes.len(), 1);
        assert_eq!(
            filtered.routes[0].route,
            expected
                .iter()
                .find(|s| s.ends_with("/forwarded"))
                .unwrap()
                .to_string()
        );
    }
}

#[test]
fn fastify_opaque_plugins_warn_even_without_route_bindings() {
    let report = analyze_project(&fixture("fastify-exports-unknown"), None, &[]).unwrap();
    let mut routes: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    routes.sort_unstable();
    assert_eq!(routes, ["/outer/inner/known", "/selected/visible"]);
    assert_eq!(report.diagnostics.len(), 2);
    for file in ["opaque.mjs", "factory.mjs"] {
        assert!(report
            .diagnostics
            .iter()
            .any(|d| d.affected_files.contains(file)));
    }
}
