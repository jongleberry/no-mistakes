use super::{path_confidence, BTreeMap, SelectedTest};
use no_mistakes_core::tests::plan_types::{PackageReasons, PathNode};

fn insert_lockfile_candidate(
    reasons: &mut PackageReasons,
    candidates: &mut BTreeMap<String, SelectedTest>,
    test_file: String,
    lockfile_rel: &str,
    path: Vec<PathNode>,
    edges: Vec<no_mistakes_core::codebase::dependencies::graph::EdgeKind>,
) {
    let confidence = path_confidence(&edges);
    let reason = reasons.reason(lockfile_rel, path, edges);
    let entry = candidates
        .entry(test_file.clone())
        .or_insert_with(|| SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file,
            confidence,
            targets: Vec::new(),
            reasons: Vec::new(),
        });
    entry.targets.clear();
    if confidence > entry.confidence {
        entry.confidence = confidence;
    }
    entry.reasons.push(reason);
}

pub fn trace_start(
    reasons: &mut PackageReasons,
    root: &std::path::Path,
    graph: &super::DepGraph,
    all_test_set: &super::HashSet<super::PathBuf>,
    playwright: Option<&super::DiscoveredTests>,
    start_node: &super::package_scope::ScopedImporterStart,
    lockfile_rel: &str,
) -> BTreeMap<String, SelectedTest> {
    use super::{
        bfs_path_find_set_from, bfs_path_find_set_prefixed, package_scope, relative_path, NodeId,
    };
    let mut candidates_map = BTreeMap::new();
    let (reachable_tests, path_parents) = match start_node {
        package_scope::ScopedImporterStart::Direct(nodes) => {
            if let Some(test_path) = nodes[0]
                .as_file()
                .filter(|path| all_test_set.contains(*path))
            {
                let rel_test = relative_path(root, test_path);
                let path = vec![reasons.name(&nodes[0], root)];
                insert_lockfile_candidate(
                    reasons,
                    &mut candidates_map,
                    rel_test,
                    lockfile_rel,
                    path,
                    Vec::new(),
                );
            }
            bfs_path_find_set_from(graph, nodes, all_test_set)
        }
        package_scope::ScopedImporterStart::Prefixed(prefixed) => {
            bfs_path_find_set_prefixed(graph, prefixed, all_test_set)
        }
    };
    if let Some(discovered) = playwright {
        let trace =
            crate::setup_candidates::Trace::package(start_node, &path_parents, lockfile_rel);
        for test in trace.candidates(root, graph, Some(discovered), None) {
            candidates_map
                .entry(test.test_file.clone())
                .and_modify(|prior| super::merge::merge_seed(prior, &test))
                .or_insert(test);
        }
    }
    for (test_node, edge_path) in reachable_tests {
        let NodeId::File(test_path) = &test_node else {
            continue;
        };

        let rel_test = relative_path(root, test_path);
        if reasons.count_only(&rel_test) {
            candidates_map
                .entry(rel_test.clone())
                .or_insert_with(|| SelectedTest::without_reasons(rel_test));
            continue;
        }
        let mut node_chain = Vec::new();
        let mut curr = test_node.clone();
        node_chain.push(reasons.name(&curr, root));
        while let Some((parent, _)) = path_parents.get(&curr) {
            node_chain.push(reasons.name(parent, root));
            curr = parent.clone();
        }
        node_chain.reverse();
        insert_lockfile_candidate(
            reasons,
            &mut candidates_map,
            rel_test,
            lockfile_rel,
            node_chain,
            edge_path,
        );
    }

    candidates_map
}
