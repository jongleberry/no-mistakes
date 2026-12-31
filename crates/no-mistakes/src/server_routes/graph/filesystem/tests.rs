use crate::server_routes::tests::root_fixture;
use crate::server_routes::{
    analyze_contracts_with_prepared, analyze_project, analyze_project_with_prepared_indexed,
    prepare_analysis, Framework, RelatedDirection,
};

#[test]
fn declared_packages_own_their_endpoints() {
    let root = root_fixture("file-endpoints");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut routes: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.framework, r.method.as_str(), r.raw_path.as_str()))
        .collect();
    routes.sort();
    use Framework::{Astro, SvelteKit};
    assert_eq!(
        routes,
        [
            (Astro, "*", "/api/**"),
            (Astro, "get", "/docs"),
            (Astro, "get", "/rss.xml"),
            (Astro, "get", "/status.json"),
            (Astro, "put", "/*-*"),
            (SvelteKit, "*", "/:lang?/*/**"),
            (SvelteKit, "get", "/:lang?/*/**"),
            (SvelteKit, "get", "/forecast"),
            (SvelteKit, "get", "/shop/items"),
            (SvelteKit, "post", "/.well-known/😀/*-*.json"),
            (SvelteKit, "query", "/.well-known/😀/*-*.json"),
        ]
    );
    for file in ["broken/svelte.config.js", "unknown/astro.config.ts"] {
        assert!(
            report.diagnostics.iter().any(|d| d.message.contains(file)),
            "{:?}",
            report.diagnostics
        );
    }
}

#[test]
fn server_queries_share_the_handler_and_client() {
    let root = root_fixture("file-endpoints/kit");
    let prepared = prepare_analysis(&root, None).unwrap();
    let indexed = analyze_project_with_prepared_indexed(&prepared, &[]).unwrap();
    let file = "src/routes/forecast/+server.ts";
    let edges = indexed.related(&["/forecast".into()], RelatedDirection::Both);
    for source in [file, "src/client.ts"] {
        assert!(edges
            .iter()
            .any(|e| e.from == source && e.to == "/forecast"));
    }
    let contracts = analyze_contracts_with_prepared(&prepared, indexed.report(), &[]).unwrap();
    assert!(contracts.mismatches.is_empty());
    assert!(contracts
        .routes
        .iter()
        .any(|r| r.file == file && r.method == "get"));
    assert!(contracts
        .client_refs
        .iter()
        .any(|r| r.matched_route.as_deref() == Some("/forecast")));
    let filtered = analyze_project(&root, None, &[file.into()]).unwrap();
    assert_eq!(filtered.routes.len(), 1);
    assert_eq!(filtered.routes[0].route, "/forecast");
}

#[test]
fn projection_preserves_reexport_locations_and_bounded_parameters() {
    let prepared = prepare_analysis(&root_fixture("file-endpoints/sky"), None).unwrap();
    for (file, pattern, line) in [
        ("src/pages/rss.xml.js", "/rss.xml", 1),
        ("src/pages/[a]-[b]/index.ts", "/<str:param>", 2),
        ("src/pages/api/[...path].ts", "/api/**", 1),
    ] {
        let path = prepared.root.join(file);
        let mut facts = prepared.facts[&path]
            .server_routes
            .as_deref()
            .unwrap()
            .clone();
        assert!(facts.routes.is_empty());
        super::project(&prepared, &path, &mut facts);
        let [site] = facts.routes.as_slice() else {
            panic!("expected one endpoint in {file}")
        };
        let route = super::expand(&prepared.root, site).unwrap();
        assert_eq!(route.line, line);
        assert_eq!(route.matching_paths, [pattern]);
    }
}
