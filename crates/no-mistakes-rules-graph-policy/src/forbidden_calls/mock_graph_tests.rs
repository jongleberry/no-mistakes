use no_mistakes_core::codebase::dependencies::graph::{
    CallRoot, CallTraversal, DepGraph, GraphBuildPlan,
};
use std::path::PathBuf;

fn mock_graph() -> (PathBuf, DepGraph) {
    let base = no_mistakes_core::test_support::rule_fixture_root(super::RULE_ID);
    let root = base.parent().unwrap().join("mock-boundaries/fixture");
    let config = no_mistakes_core::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let graph = DepGraph::build_with_plan(
        &root,
        &config,
        GraphBuildPlan {
            calls: true,
            imports: true,
            mock_boundaries: true,
            ..Default::default()
        },
    )
    .unwrap();
    (root, graph)
}

#[test]
fn mock_selection_does_not_prune_the_canonical_call_graph() {
    let (root, graph) = mock_graph();
    let roots = graph.expand_call_roots(&[CallRoot::File(root.join("src/full.mts"))]);
    let ordinary = graph.call_source_nodes(&roots, CallTraversal::Transitive, None);
    assert!(ordinary.iter().any(|node| node
        .as_file()
        .is_some_and(|file| file.ends_with("src/analysis.mts"))));
    let mocked = graph.call_source_nodes_with_root_mocks(&roots, None);
    assert!(!mocked.iter().any(|node| node
        .as_file()
        .is_some_and(|file| file.ends_with("src/analysis.mts"))));
    assert_eq!(
        ordinary,
        graph.call_source_nodes(&roots, CallTraversal::Transitive, None)
    );
}

#[test]
fn mixed_mock_roots_share_one_ordinary_source_union() {
    let (root, graph) = mock_graph();
    let ordinary = graph.expand_call_roots(&[
        CallRoot::File(root.join("src/real.mts")),
        CallRoot::File(root.join("src/shadow.mts")),
    ]);
    let expected = graph.call_source_nodes(&ordinary, CallTraversal::Transitive, None);
    let mut mixed = ordinary;
    mixed.extend(graph.expand_call_roots(&[CallRoot::File(root.join("src/full.mts"))]));
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let selected = no_mistakes_core::diagnostics::with_observer(Some(observer.clone()), || {
        graph.call_source_nodes_with_root_mocks(&mixed, None)
    });
    assert!(expected.is_subset(&selected));
    assert_eq!(
        observer
            .snapshot()
            .work
            .get("graph.call_source_nodes.expanded"),
        Some(&(expected.len() as u64)),
        "ordinary roots must share one traversal even when a mocked root is present"
    );
}
