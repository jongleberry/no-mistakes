// no-mistakes-disable-file test-correspondence: exercises shadowed fetch, custom Playwright fixtures, and uncertain route matching end-to-end
use super::*;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, NodeId};
use crate::codebase::ts_resolver::load_tsconfig;

fn dependents_of(graph: &DepGraph, root: &Path, target: &str) -> Vec<String> {
    let mut out: Vec<String> = graph
        .dependents_of_node(&NodeId::file(root.join(target)))
        .into_iter()
        .flatten()
        .filter_map(|(node, _)| {
            node.as_file()
                .and_then(|p| p.strip_prefix(root).ok())
                .map(|rel| rel.to_string_lossy().replace('\\', "/"))
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

fn client_edges_from(report: &ProjectReport) -> Vec<String> {
    let mut out: Vec<String> = report
        .edges
        .iter()
        .filter(|edge| edge.kind == EdgeKind::ClientCall)
        .map(|edge| edge.from.clone())
        .collect();
    out.sort();
    out.dedup();
    out
}

#[test]
fn shadowed_fetch_is_excluded_from_dependents_and_server_related() {
    let root = crate::codebase::ts_resolver::normalize_path(&root_fixture("shadowed-fetch"));
    let tsconfig = load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let graph = DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::all()).unwrap();
    let report = analyze_project(&root, None, &[]).unwrap();

    assert_eq!(
        dependents_of(&graph, &root, "api/items.ts"),
        vec!["src/outer-scope.ts", "src/real.ts"]
    );
    assert_eq!(
        client_edges_from(&report),
        vec!["src/outer-scope.ts", "src/real.ts"]
    );
}

#[test]
fn custom_playwright_page_fixtures_link_in_dependents_and_server_related() {
    let root =
        crate::codebase::ts_resolver::normalize_path(&root_fixture("playwright-custom-fixtures"));
    let tsconfig = load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let graph = DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::all()).unwrap();
    let report = analyze_project(&root, None, &[]).unwrap();

    let expected = vec![
        "e2e/forward-alias.spec.ts",
        "e2e/imported.spec.ts",
        "e2e/interface-extends.spec.ts",
        "e2e/same-file-alias.spec.ts",
        "e2e/same-file-fixture-callback.spec.ts",
        "e2e/same-file-hooks.spec.ts",
        "e2e/same-file.spec.ts",
    ];
    assert_eq!(dependents_of(&graph, &root, "api/items.ts"), expected);
    assert_eq!(client_edges_from(&report), expected);
}

#[test]
fn server_edges_mark_uncertain_method_and_affix_matches() {
    let root = root_fixture("method-and-affix-matching");
    let report = analyze_project(&root, None, &[]).unwrap();
    let edge_uncertain = |from: &str, to: &str| {
        report
            .edges
            .iter()
            .find(|edge| edge.kind == EdgeKind::ClientCall && edge.from == from && edge.to == to)
            .map(|edge| edge.uncertain)
    };
    assert_eq!(
        edge_uncertain("src/items-unknown-method-client.ts", "/api/items"),
        Some(true)
    );
    assert_eq!(
        edge_uncertain("src/items-post-client.ts", "/api/items"),
        Some(false)
    );
    assert_eq!(
        edge_uncertain("src/docs-dynamic-client.ts", "/api/docs/*"),
        Some(false)
    );
    assert_eq!(
        edge_uncertain("src/notes-dynamic-client.ts", "/api/notes/*"),
        Some(true)
    );
    assert_eq!(
        edge_uncertain("src/notes-md-client.ts", "/api/notes/*"),
        Some(false)
    );
}

fn nav_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(name)
        .canonicalize()
        .unwrap()
}

#[test]
fn navigation_links_stay_narrow_when_page_matches_certainly() {
    let root = crate::codebase::ts_resolver::normalize_path(&nav_fixture(
        "navigation-page-vs-suffixed-route",
    ));
    let tsconfig = load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let graph = DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::all()).unwrap();
    let report = analyze_project(&root, None, &[]).unwrap();

    let api_deps = dependents_of(&graph, &root, "api/plain.ts");
    assert!(!api_deps.iter().any(|p| p == "web/components/card.tsx"));
    assert!(!api_deps
        .iter()
        .any(|p| p == "web/components/guide-card.tsx"));
    assert!(!api_deps
        .iter()
        .any(|p| p == "web/components/user-nav-item.ts"));
    assert!(!api_deps.iter().any(|p| p == "web/components/user-link.tsx"));
    assert!(api_deps.iter().any(|p| p == "src/fetch-article.ts"));
    assert!(api_deps
        .iter()
        .any(|p| p == "web/components/explicit-md-link.tsx"));
    assert!(api_deps
        .iter()
        .any(|p| p == "web/components/orphan-link.tsx"));
    assert!(api_deps
        .iter()
        .any(|p| p == "web/components/tutorial-link.tsx"));
    assert!(
        dependents_of(&graph, &root, "web/app/article/[id]/page.tsx")
            .iter()
            .any(|p| p == "web/components/card.tsx")
    );
    let user_deps = dependents_of(&graph, &root, "web/app/user/[id]/page.tsx");
    assert!(user_deps
        .iter()
        .any(|p| p == "web/components/user-nav-item.ts"));
    assert!(user_deps
        .iter()
        .any(|p| p == "web/components/user-link.tsx"));

    let callers = client_edges_from(&report);
    assert!(!callers.iter().any(|p| p == "web/components/card.tsx"));
    assert!(!callers.iter().any(|p| p == "web/components/guide-card.tsx"));
    assert!(!callers
        .iter()
        .any(|p| p == "web/components/user-nav-item.ts"));
    assert!(!callers.iter().any(|p| p == "web/components/user-link.tsx"));
    let edge_uncertain = |from: &str, to: &str| {
        report
            .edges
            .iter()
            .find(|e| e.kind == EdgeKind::ClientCall && e.from == from && e.to == to)
            .map(|e| e.uncertain)
    };
    assert_eq!(
        edge_uncertain("web/components/explicit-md-link.tsx", "/article/*"),
        Some(false)
    );
    assert_eq!(
        edge_uncertain("web/components/orphan-link.tsx", "/orphan/*"),
        Some(true)
    );
    assert_eq!(
        edge_uncertain("web/components/tutorial-link.tsx", "/tutorial/*"),
        Some(true)
    );
    assert_eq!(
        edge_uncertain("src/fetch-article.ts", "/article/*"),
        Some(true)
    );

    let fr_root = crate::codebase::ts_resolver::normalize_path(&nav_fixture(
        "navigation-page-vs-suffixed-route-frontend-root",
    ));
    let fr_tsconfig = load_tsconfig(&fr_root.join("tsconfig.json")).unwrap();
    let fr_graph =
        DepGraph::build_with_plan(&fr_root, &fr_tsconfig, GraphBuildPlan::all()).unwrap();
    let fr_report = analyze_project(&fr_root, None, &[]).unwrap();
    let fr_deps = dependents_of(&fr_graph, &fr_root, "api/plain.ts");
    assert!(!fr_deps.iter().any(|p| p == "web/components/card.tsx"));
    assert!(fr_deps.iter().any(|p| p == "src/fetch-article.ts"));
    assert!(
        dependents_of(&fr_graph, &fr_root, "web/app/article/[id]/page.tsx")
            .iter()
            .any(|p| p == "web/components/card.tsx")
    );
    assert!(!client_edges_from(&fr_report)
        .iter()
        .any(|p| p == "web/components/card.tsx"));
    assert!(client_edges_from(&fr_report)
        .iter()
        .any(|p| p == "src/fetch-article.ts"));
}

#[test]
fn non_ts_client_calls_are_not_marked_uncertain_in_server_edges_or_related() {
    let root = root_fixture("non-ts-client-certainty");
    let report = analyze_project(&root, None, &[]).unwrap();
    let related = related::related(
        &report,
        &["api/notes.ts".to_string()],
        RelatedDirection::Both,
    );
    let edge_uncertain = |edges: &[Edge], from: &str, to: &str| {
        edges
            .iter()
            .find(|e| e.kind == EdgeKind::ClientCall && e.from == from && e.to == to)
            .map(|e| e.uncertain)
    };
    assert_eq!(
        edge_uncertain(&report.edges, "src/ts-client.ts", "/api/notes/*"),
        Some(true)
    );
    assert_eq!(
        edge_uncertain(&report.edges, "go-client/client.go", "/api/notes/*"),
        Some(false)
    );
    assert_eq!(
        edge_uncertain(&related, "src/ts-client.ts", "/api/notes/*"),
        Some(true)
    );
    assert_eq!(
        edge_uncertain(&related, "go-client/client.go", "/api/notes/*"),
        Some(false)
    );
}
