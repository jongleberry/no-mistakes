use super::{
    dependency_selection_edge_admissible, CandidateContext, Confidence, ImpactReason, NodeId,
    SelectedTest,
};
use no_mistakes_core::tests::plan::{impact_reason_label, relative_path, slash_node_name};
use std::collections::{BTreeMap, HashMap, VecDeque};

pub(super) fn add_possible(
    context: CandidateContext<'_>,
    selected: &mut BTreeMap<String, SelectedTest>,
) {
    let graph = context.graph;
    for changed in context.changed_files {
        let start = NodeId::file(changed);
        let mut queue = VecDeque::from([start.clone()]);
        let mut parents = HashMap::new();
        // Confirmed paths already won in graph_candidates. Carry uncertainty
        // through helpers and further extension calls without adding edges.
        while let Some(node) = queue.pop_front() {
            let Some(path) = node.as_file() else { continue };
            if context.all_test_set.contains(path) && node != start {
                let file = relative_path(context.root, path);
                if !context.used.contains(&file) && !selected.contains_key(&file) {
                    let mut chain = vec![file.clone()];
                    let mut via = Vec::new();
                    let mut current = &node;
                    while let Some((parent, label)) = parents.get(current) {
                        chain.push(slash_node_name(parent, context.root));
                        via.push(String::from(*label));
                        current = parent;
                    }
                    if via.iter().any(|v| v == "possible-kotlin-extension") {
                        chain.reverse();
                        via.reverse();
                        let reason = ImpactReason::new(
                            relative_path(context.root, changed),
                            chain,
                            via,
                            Vec::new(),
                        );
                        selected.insert(
                            file.clone(),
                            SelectedTest {
                                test_file: file,
                                confidence: Confidence::Low,
                                kind: None,
                                native_scope: Default::default(),
                                reasons: vec![reason],
                                targets: Vec::new(),
                            },
                        );
                    }
                }
            }
            let ordinary = graph
                .dependents_of_node(&node)
                .into_iter()
                .flatten()
                .filter(|(_, kind)| dependency_selection_edge_admissible(**kind, node == start))
                .map(|(user, kind)| (user.clone(), impact_reason_label(*kind)));
            let possible = graph
                .possible_kotlin_callers(path)
                .map(|user| (NodeId::file(user), "possible-kotlin-extension"));
            for (user, label) in ordinary.chain(possible) {
                if user != start && !parents.contains_key(&user) {
                    parents.insert(user.clone(), (node.clone(), label));
                    queue.push_back(user);
                }
            }
        }
    }
}
