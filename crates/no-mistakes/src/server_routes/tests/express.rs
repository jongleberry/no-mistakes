use super::{analyze_project, root_fixture};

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
        ]
    );
}
