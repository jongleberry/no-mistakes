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
            let file = prepared.facts.get(path)?.server_routes.as_deref()?;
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
fn inline_commonjs_router_uses_its_mount_path() {
    let report = analyze_project(&fixture("inline-router"), None, &[]).unwrap();
    let paths: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    assert_eq!(paths, ["/market/bolts", "/hours"]);
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].file, "uncertain.js");
    assert_eq!(report.diagnostics[0].line, 3);
}

#[test]
fn inline_commonjs_router_composes_at_registration_and_rejects_conditional_exports() {
    let report = analyze_project(&fixture("inline-nested"), None, &[]).unwrap();
    let paths: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    assert_eq!(paths, ["/car", "/fleet/water/ferry"]);
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].line, 6);
}

#[test]
fn inline_commonjs_router_tracks_computed_export_writes() {
    let report = analyze_project(&fixture("inline-computed"), None, &[]).unwrap();
    let paths: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    assert_eq!(paths, ["/rafts", "/lake/boats", "/speed"]);
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].line, 4);
}

#[test]
fn inline_commonjs_router_uses_factory_receiver_evidence_and_warns_on_dynamic_mounts() {
    let report = analyze_project(&fixture("inline-factory"), None, &[]).unwrap();
    let paths: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    assert_eq!(paths, ["/gallery/west/art"]);
    let lines: Vec<_> = report.diagnostics.iter().map(|d| d.line).collect();
    assert_eq!(lines, [4, 5]);
}

#[test]
fn inline_commonjs_router_keeps_ancestor_mounts_under_file_filters() {
    for (case, file) in [
        ("inline-router", "goods.js"),
        ("inline-nested", "boats.js"),
        ("inline-factory", "rooms.js"),
    ] {
        let root = fixture(case);
        let all = analyze_project(&root, None, &[]).unwrap();
        let selected = analyze_project(&root, None, &[file.into()]).unwrap();
        let expected: Vec<_> = all.routes.into_iter().filter(|r| r.file == file).collect();
        assert_eq!(expected.len(), 1);
        assert_eq!(selected.routes, expected, "{case}");
        let warnings: Vec<_> = selected.diagnostics.iter().map(|d| d.line).collect();
        // The outer prefix can affect rooms. The dynamic module has no
        // connection to this already mounted child.
        assert_eq!(
            warnings,
            (case == "inline-factory").then_some(4).as_slice(),
            "{case}"
        );
    }
}

#[test]
fn inline_commonjs_router_warns_for_selected_child_with_uncertain_export() {
    let root = fixture("inline-computed");
    let report = analyze_project(&root, None, &["tide.js".into()]).unwrap();
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].file, "app.js");
    assert_eq!(report.diagnostics[0].line, 4);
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
        let route = expected.iter().find(|s| s.ends_with("/forwarded")).unwrap();
        assert_eq!(filtered.routes[0].route, *route);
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
