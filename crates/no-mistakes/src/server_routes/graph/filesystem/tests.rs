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
            (SvelteKit, "*", "/*/**"),
            (SvelteKit, "*", "/*/*/**"),
            (SvelteKit, "get", "/*/**"),
            (SvelteKit, "get", "/*/*/**"),
            (SvelteKit, "get", "/forecast"),
            (SvelteKit, "get", "/opt/*/x"),
            (SvelteKit, "get", "/opt/x"),
            (SvelteKit, "get", "/shop/items"),
            (SvelteKit, "post", "/.well-known/😀/*-*.json"),
            (SvelteKit, "query", "/.well-known/😀/*-*.json"),
        ]
    );
    for file in ["broken/svelte.config.js", "unknown/astro.config.ts"] {
        assert!(
            report.diagnostics.iter().any(|d| d.file == file),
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
        super::project(
            &prepared,
            &path,
            &mut facts,
            &mut super::Warnings::default(),
        );
        let [site] = facts.routes.as_slice() else {
            panic!("expected one endpoint in {file}")
        };
        let route = super::expand(&prepared.root, site).unwrap();
        assert_eq!(route.line, line);
        assert_eq!(route.matching_paths, [pattern]);
    }
}

#[test]
fn optional_segment_has_two_inventory_and_contract_paths() {
    let prepared = prepare_analysis(&root_fixture("file-endpoints/optional"), None).unwrap();
    let report = analyze_project_with_prepared_indexed(&prepared, &[]).unwrap();
    let contracts = analyze_contracts_with_prepared(&prepared, report.report(), &[]).unwrap();
    let mut matches: Vec<_> = contracts
        .client_refs
        .iter()
        .map(|r| (r.route.as_str(), r.matched_route.as_deref()))
        .collect();
    matches.sort();
    assert_eq!(
        matches,
        [("/opt/en/x", Some("/opt/*/x")), ("/opt/x", Some("/opt/x"))]
    );
}

#[test]
fn config_diagnostics_group_handlers_and_preserve_source_lines() {
    for (app, file, line) in [
        ("dynamic", "svelte.config.js", 4),
        ("variable", "astro.config.mjs", 3),
    ] {
        let root = root_fixture(&format!("file-endpoints/{app}"));
        let prepared = prepare_analysis(&root, None).unwrap();
        let indexed = analyze_project_with_prepared_indexed(&prepared, &[]).unwrap();
        assert!(indexed.report().routes.is_empty());
        let [warning] = indexed.report().diagnostics.as_slice() else {
            panic!("expected a single warning for {app}")
        };
        assert_eq!((warning.file.as_str(), warning.line), (file, line));
        assert!(warning
            .message
            .contains("No endpoints are listed for this app"));
        assert_eq!(warning.affected_files.len(), 2);
        for handler in &warning.affected_files {
            let filtered = analyze_project(&root, None, std::slice::from_ref(handler)).unwrap();
            assert_eq!(filtered.diagnostics.len(), 1);
            assert_eq!(filtered.diagnostics[0].file, file);
        }
    }
}

#[test]
fn route_globs_excluding_framework_config_preserve_endpoints() {
    for (case, expected_route, expected_framework) in [
        ("glob-config", "/v2/ping", Framework::SvelteKit),
        ("glob-config-astro", "/blog/feed.json", Framework::Astro),
    ] {
        let root = root_fixture(&format!("file-endpoints-cases/{case}"));
        let report = analyze_project(&root, None, &[]).unwrap();
        assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
        assert_eq!(report.routes.len(), 1, "{:?}", report.routes);
        assert_eq!(report.routes[0].route, expected_route);
        assert_eq!(report.routes[0].framework, expected_framework);
    }
}

#[test]
fn contracts_follow_filesystem_specificity_and_implicit_head() {
    let root = root_fixture("file-endpoints-cases/precedence");
    let prepared = prepare_analysis(&root, None).unwrap();
    let indexed = analyze_project_with_prepared_indexed(&prepared, &[]).unwrap();
    let contracts = analyze_contracts_with_prepared(&prepared, indexed.report(), &[]).unwrap();
    let mut matches: Vec<_> = contracts
        .client_refs
        .iter()
        .map(|r| (r.line, r.route.as_str(), r.matched_route.as_deref()))
        .collect();
    matches.sort();
    assert_eq!(
        matches,
        [
            (2, "/users/me", Some("/users/me")),
            (3, "/users/42", Some("/users/*")),
            (4, "/users/a/b", Some("/users/**")),
            (5, "/users/42", Some("/users/*")),
            (6, "/health", Some("/health")),
        ]
    );
}

#[test]
fn star_reexport_and_unreadable_manifest_emit_warnings() {
    let star_root = root_fixture("file-endpoints-cases/star-reexport");
    let star = analyze_project(&star_root, None, &[]).unwrap();
    assert!(star.routes.is_empty());
    let [star_diag] = star.diagnostics.as_slice() else {
        panic!("expected one export * warning: {:?}", star.diagnostics)
    };
    assert_eq!(
        (star_diag.file.as_str(), star_diag.line),
        ("src/routes/star/+server.ts", 3)
    );
    assert!(star_diag.message.contains("export *"));

    let bad_root = root_fixture("file-endpoints-cases/bad-manifest");
    let bad = analyze_project(&bad_root, None, &[]).unwrap();
    assert!(bad.routes.is_empty());
    let [bad_diag] = bad.diagnostics.as_slice() else {
        panic!(
            "expected one unreadable manifest warning: {:?}",
            bad.diagnostics
        )
    };
    assert_eq!((bad_diag.file.as_str(), bad_diag.line), ("package.json", 1));
    assert!(bad_diag.message.contains("package.json"));
}

#[test]
fn contracts_rank_suffixed_rest_ahead_of_bare_rest_and_keep_docs_ahead_of_docs_rest() {
    let root = root_fixture("file-endpoints-cases/rest-precedence");
    let prepared = prepare_analysis(&root, None).unwrap();
    let indexed = analyze_project_with_prepared_indexed(&prepared, &[]).unwrap();
    let contracts = analyze_contracts_with_prepared(&prepared, indexed.report(), &[]).unwrap();
    let mut matches: Vec<_> = contracts
        .client_refs
        .iter()
        .map(|r| (r.line, r.route.as_str(), r.matched_route.as_deref()))
        .collect();
    matches.sort();
    assert_eq!(
        matches,
        [
            (2, "/x/raw", Some("/**/raw")),
            (3, "/x/raw", Some("/**/raw")),
            (4, "/docs", Some("/docs")),
            (5, "/docs", Some("/docs")),
            (6, "/docs/guide", Some("/docs/**")),
            (7, "/docs/guide", Some("/docs/**")),
            (8, "/other/path", Some("/**")),
            (9, "/x/raw", Some("/**/raw")),
        ]
    );
    assert!(
        contracts.mismatches.is_empty(),
        "{:?}",
        contracts.mismatches
    );
    assert_eq!(contracts.unjudged.len(), 1, "{:?}", contracts.unjudged);
    let unjudged = &contracts.unjudged[0];
    assert_eq!(unjudged.line, 9);
    assert_eq!(unjudged.route, "/x/raw");
    assert_eq!(unjudged.query_params, vec!["fmt"]);
    assert_eq!(unjudged.reason, "unknown-fetch-method");
}

#[test]
fn contracts_rank_suffixed_optionals_ahead_of_bare_optionals() {
    let root = root_fixture("file-endpoints-cases/optional-precedence");
    let prepared = prepare_analysis(&root, None).unwrap();
    let indexed = analyze_project_with_prepared_indexed(&prepared, &[]).unwrap();
    let contracts = analyze_contracts_with_prepared(&prepared, indexed.report(), &[]).unwrap();
    let mut matches: Vec<_> = contracts
        .client_refs
        .iter()
        .map(|r| (r.line, r.route.as_str(), r.matched_route.as_deref()))
        .collect();
    matches.sort();
    assert_eq!(
        matches,
        [
            (2, "/about", Some("/:a?/:b?/about")),
            (3, "/about", Some("/:a?/:b?/about")),
            (4, "/x/about", Some("/:a?/:b?/about")),
            (5, "/x/about", Some("/:a?/:b?/about")),
            (6, "/x/y", Some("/:a?/:b?")),
        ]
    );
}
