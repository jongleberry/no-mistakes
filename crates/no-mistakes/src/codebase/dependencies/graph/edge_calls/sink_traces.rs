pub type CallEdgeExclusions = FxHashMap<NodeId, FxHashSet<NodeId>>;

pub struct CallSinkSearch {
    pub traces: Vec<CallTrace>,
    pub reached: FxHashSet<NodeId>,
}

impl DepGraph {
    /// Traverse canonical calls in FIFO order, materializing only requested sink paths.
    /// The root itself remains the consumer's responsibility, as in `call_traces`.
    pub fn call_traces_to_sinks_excluding(
        &self,
        root: &NodeId,
        sinks: &FxHashSet<&NodeId>,
        excluded: &FxHashSet<&NodeId>,
    ) -> Vec<CallTrace> {
        self.call_sink_search_to_sinks_excluding_edges(root, sinks, excluded, None)
            .traces
    }

    /// Same sink search, additionally omitting selected canonical call edges.
    /// Edge exclusions are keyed by their canonical source node and are sparse:
    /// consumers index only the edges their policy proves unreachable, never a
    /// parallel copy of the graph's forward adjacency.
    pub fn call_sink_search_to_sinks_excluding_edges(
        &self,
        root: &NodeId,
        sinks: &FxHashSet<&NodeId>,
        excluded: &FxHashSet<&NodeId>,
        excluded_edges: Option<&CallEdgeExclusions>,
    ) -> CallSinkSearch {
        self.call_sink_search_where(root, sinks, excluded, |from, to| {
            !excluded_edges
                .is_some_and(|edges| edges.get(from).is_some_and(|targets| targets.contains(to)))
        })
    }

    /// Apply the edge policy before marking a neighbor seen. A rejected
    /// shortcut must leave the node available to a longer accepted path.
    pub fn call_sink_search_where(
        &self,
        root: &NodeId,
        sinks: &FxHashSet<&NodeId>,
        excluded: &FxHashSet<&NodeId>,
        accepts: impl Fn(&NodeId, &NodeId) -> bool,
    ) -> CallSinkSearch {
        let edges = self.traversal_edges();
        let mut out = Vec::new();
        let mut reached = fx_set();
        for root in normalize_nodes(&self.resolve_display_callable(root)) {
            if excluded.contains(&root) {
                continue;
            }
            let mut seen = fx_set();
            // Borrow graph identities; indices retain first-predecessor ties without
            // cloning an entire prefix at every intermediate call.
            let mut queue = vec![(&root, None::<usize>)];
            seen.insert(&root);
            let mut cursor = 0;
            while cursor < queue.len() {
                let node = queue[cursor].0;
                if let Some(neighbors) = edges.forward_neighbors(node) {
                    for (neighbor, kind) in neighbors {
                        if *kind != EdgeKind::Call
                            || excluded.contains(neighbor)
                            || !accepts(node, neighbor)
                            || !seen.insert(neighbor)
                        {
                            continue;
                        }
                        let index = queue.len();
                        queue.push((neighbor, Some(cursor)));
                        if sinks.contains(neighbor) {
                            let mut nodes = Vec::new();
                            let mut predecessor = Some(index);
                            while let Some(index) = predecessor {
                                nodes.push(queue[index].0.clone());
                                predecessor = queue[index].1;
                            }
                            nodes.reverse();
                            record_call_path!();
                            out.push(CallTrace {
                                root: root.clone(),
                                target: neighbor.clone(),
                                nodes,
                            });
                        }
                    }
                }
                cursor += 1;
            }
            reached.extend(seen.iter().map(|node| (*node).clone()));
        }
        CallSinkSearch {
            traces: out,
            reached,
        }
    }
}
