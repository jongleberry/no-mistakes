use super::analyze_project;
use crate::server_routes::tests::fixture;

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
