use super::{fixture, metadata_apps};

#[test]
fn finite_registrations_and_configured_next_handlers() {
    use crate::codebase::ts_source::facts::react_analysis::ServerRouteProjectionFiles;
    use crate::server_routes::{
        analyze_project_with_prepared, prepare_analysis, routes_from_prepared_facts_with_catalog,
    };
    let root = fixture("finite-registrations");
    let prepared = prepare_analysis(&root, None).unwrap();
    let report = analyze_project_with_prepared(&prepared, &[]).unwrap();
    let apps = metadata_apps(
        &root,
        prepared.config.as_ref().unwrap(),
        &prepared.source_files,
    );
    let graph = routes_from_prepared_facts_with_catalog(
        &root,
        &prepared.tsconfig,
        None,
        ServerRouteProjectionFiles {
            route_files: &[no_mistakes_invocation::RepoPath::resolve_os_path(
                &root,
                "api/index.ts",
            )],
            all_files: &prepared.source_files,
            metadata_apps: &apps,
        },
        &prepared.facts,
        &prepared.session,
    );
    assert_eq!(graph.routes, report.routes);
    let mut sites = report
        .routes
        .iter()
        .map(|route| (route.method.as_str(), route.raw_path.as_str(), route.line))
        .collect::<Vec<_>>();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            ("get", "/a.txt", 6),
            ("get", "/b.txt", 6),
            ("get", "/bulletins/:id.md", 19),
            ("get", "/callback", 9),
            ("get", "/news.md", 10),
            ("get", "/one", 5),
            ("get", "/prefix/x", 8),
            ("get", "/prefix/y", 8),
            ("get", "/status", 1),
            ("get", "/two", 5),
            ("head", "/status", 2),
            ("post", "/entry", 7),
        ]
    );
    let mut warnings = report
        .diagnostics
        .iter()
        .filter(|warning| warning.file == "api/index.ts" && warning.message.contains("iteration"))
        .map(|warning| warning.line)
        .collect::<Vec<_>>();
    warnings.sort_unstable();
    assert_eq!(warnings, [11, 14, 17, 20, 21, 22]);
}
