use super::*;
use std::path::PathBuf;
use std::sync::Arc;

pub(crate) fn prepared_with_empty_client_relationships(
    root: PathBuf,
    tsconfig: crate::codebase::ts_resolver::TsConfig,
    config: crate::config::v2::NoMistakesConfig,
    session: Arc<crate::codebase::analysis_session::AnalysisSession>,
) -> crate::server_routes::PreparedServerAnalysis {
    let client_relationships =
        super::super::graph::PreparedClientRelationships::new(&[], &tsconfig, &session);
    crate::server_routes::PreparedServerAnalysis {
        root,
        source_files: Arc::new(Vec::new()),
        tsconfig,
        config: Some(config),
        facts: crate::codebase::ts_source::facts::TsFactMap::default(),
        client_relationships,
        session,
    }
}

pub(crate) fn merge_language_route_facts(
    prepared: &crate::server_routes::PreparedServerAnalysis,
    facts: &mut crate::server_routes::model::FileFactsMap,
) {
    super::super::lang::merge_language_route_facts_with_calls(prepared, facts, None, None);
}

#[test]
fn heuristic_get_and_delete_skip_options_and_literal_only_args() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/ast-snippets/server-routes/fixture/heuristic-config-get.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = crate::ast::with_program(&path, &source, |program, _| {
        crate::server_routes::extract::extract_program(&path, &source, program)
    })
    .unwrap();
    let routes: Vec<_> = facts
        .routes
        .iter()
        .map(|route| (route.method.as_str(), route.raw_path.as_str()))
        .collect();
    assert_eq!(
        routes,
        vec![
            ("get", "/real"),
            ("get", "/with-opts"),
            ("get", "/a"),
            ("get", "/b"),
            ("delete", "/c"),
            ("get", "/d"),
            ("get", "/f"),
            ("get", "/g"),
            ("get", "/h"),
            ("get", "/e"),
        ]
    );
}

#[test]
fn stored_client_calls_match_braced_and_literal_server_routes() {
    let root = PathBuf::from("/repo");
    let server = root.join("server.ts");
    let client = root.join("client.dart");
    let route_site = |raw_path: &str| RouteSite {
        file: server.clone(),
        line: 1,
        binding: String::new(),
        method: "*".to_string(),
        raw_path: raw_path.to_string(),
        path: raw_path.to_string(),
        query_params: Vec::new(),
        framework: Framework::Heuristic,
        implicit_head: false,
    };
    let routes = vec![route_site("/users/{id}"), route_site("/health")];
    let mut facts = FileFactsMap::from_iter([
        (
            server,
            FileFacts {
                routes,
                ..Default::default()
            },
        ),
        (
            client,
            FileFacts {
                client_calls: vec!["/users/42".to_string(), "/health".to_string()],
                ..Default::default()
            },
        ),
    ]);
    let tsconfig = crate::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        paths: Vec::new(),
        base_url: None,
    };
    let resolver = crate::codebase::ts_resolver::ImportResolver::new(&tsconfig);
    let report = graph::build_report_with_resolver(&root, &mut facts, None, &resolver);
    assert!(report.edges.contains(&Edge {
        calls: Vec::new(),
        from: "client.dart".to_string(),
        to: "/users/{id}".to_string(),
        kind: EdgeKind::ClientCall,
        uncertain: false,
    }));
    assert!(report.edges.contains(&Edge {
        calls: Vec::new(),
        from: "client.dart".to_string(),
        to: "/health".to_string(),
        kind: EdgeKind::ClientCall,
        uncertain: false,
    }));
}

#[test]
fn msw_handlers_leave_shadowed_router_visible() {
    let report = analyze_project(&fixture("msw-handlers"), None, &[]).unwrap();
    let mut paths: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["/direct", "/live", "/nested"]);
}

#[test]
fn configured_clients_keep_sites_through_both_directions() {
    let root = root_fixture("configured-clients");
    let indexed = analyze_project_indexed(&root, None, &[]).unwrap();
    let report = indexed.report();
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].file, "src/unknown.ts");
    assert_eq!(report.diagnostics[0].line, 2);
    assert_eq!(indexed.edge_view(&[], None), report.edges);
    let roots = ["api/items.ts".to_owned()];
    let both = indexed.related(&roots, RelatedDirection::Both);
    assert_eq!(both, related(report, &roots, RelatedDirection::Both));
    let mut sites = Vec::new();
    for edge in report
        .edges
        .iter()
        .filter(|edge| edge.kind == EdgeKind::ClientCall)
    {
        assert_eq!(edge.to, "/items/*");
        assert!(!edge.calls.is_empty());
        for call in &edge.calls {
            sites.push((
                edge.from.as_str(),
                call.line,
                call.method.as_str(),
                call.path.as_str(),
            ));
        }
    }
    assert_eq!(
        &sites[..2],
        &[
            ("src/page.tsx", 3, "POST", "/items/7"),
            ("src/page.tsx", 4, "POST", "/items/8")
        ]
    );
    assert_eq!(sites.len(), 4);
    assert_eq!(sites[2].0, "src/use-item.ts");
    assert_eq!(sites[2].2, "GET");
    assert_eq!(sites[2].3, "/items/*");
    assert_eq!(
        sites[3],
        ("src/verbs.ts", 3, "unknown", "/items/42?view=card")
    );
    let contracts = analyze_contracts(&root, None, report, &[]).unwrap();
    assert!(contracts.client_refs.is_empty());
    assert!(contracts.mismatches.is_empty());
    assert!(contracts.unjudged.is_empty());
    assert!(contracts.diagnostics.is_empty());
    assert!(both
        .iter()
        .any(|e| e.to == "src/page.tsx" && e.calls.len() == 2));
}
