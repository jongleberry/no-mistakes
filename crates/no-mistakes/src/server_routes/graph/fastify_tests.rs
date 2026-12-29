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
fn fastify_plugin_mounts_warn_only_for_unresolved_registrations() {
    let local = vec![
        "/first/nested/info",
        "/list",
        "/second/nested/info",
        "/sub/detail",
    ];
    let named = vec!["/api/list", "/public", "/shop/orders", "/v2/report"];
    let visible = vec!["/list", "/sub/detail"];
    let opaque = vec!["plugins/default.mjs", "plugins/named.mjs"];
    for (case, expected, omitted) in [
        ("fastify-opaque-loader", vec![], opaque),
        ("fastify-local", local, vec![]),
        ("fastify-named-wrappers", named, vec![]),
        ("fastify-local-gap", visible, vec!["plugins/users.mjs"]),
        ("fastify-external-star", vec![], vec!["barrel.mjs"]),
    ] {
        let report = analyze_project(&fixture(case), None, &[]).unwrap();
        let mut routes: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
        routes.sort_unstable();
        assert_eq!(routes, expected, "{case}");
        let warnings = &report.diagnostics;
        assert_eq!(warnings.len(), usize::from(!omitted.is_empty()), "{case}");
        if let Some(gap) = warnings.first() {
            let files: Vec<_> = gap.affected_files.iter().map(String::as_str).collect();
            assert_eq!(files, omitted, "{case}");
        }
    }
}

mod matrix;
mod receivers;

#[test]
fn server_import_demand_tracks_possible_autoload_sources() {
    for name in ["express", "hono", "fastify-imported"] {
        let prepared = super::prepare_analysis(&fixture(name), None).unwrap();
        assert!(!prepared.facts.plan().imports, "{name}");
    }
    for name in ["fastify-loads", "escaped-loader"] {
        let prepared = super::prepare_analysis(&fixture(name), None).unwrap();
        assert!(prepared.facts.plan().imports, "{name}");
    }
    let report = analyze_project(&fixture("escaped-loader"), None, &[]).unwrap();
    assert!(report.routes.is_empty());
    assert!(report.diagnostics.iter().any(|diagnostic| {
        diagnostic
            .affected_files
            .iter()
            .any(|file| file == "routes/leaf.ts")
    }));
}
