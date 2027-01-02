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
