impl DepGraph {
    pub fn call_source_nodes_with_root_mocks(
        &self,
        roots: &[NodeId],
        max_depth: Option<usize>,
    ) -> FxHashSet<NodeId> {
        if !roots
            .iter()
            .filter_map(NodeId::as_file)
            .any(|file| self.root_mock_boundaries.contains_key(file))
        {
            return self.call_source_nodes(roots, CallTraversal::Transitive, max_depth);
        }
        let mut groups: FxHashMap<Option<&Path>, Vec<NodeId>> = fx_map();
        for root in roots {
            groups.entry(root.as_file()).or_default().push(root.clone());
        }
        let mut selected = fx_set();
        let mut ordinary = Vec::new();
        for (file, roots) in groups {
            let Some(boundaries) = file.and_then(|file| self.root_mock_boundaries.get(file)) else {
                ordinary.extend(roots);
                continue;
            };
            if boundaries.blocked.is_empty() {
                ordinary.extend(roots);
                ordinary.extend(boundaries.factories.iter().cloned());
                continue;
            }
            selected.extend(self.walk_with_mock_boundaries(
                &roots,
                max_depth,
                boundaries,
                &ComponentLoads::default(),
            ));
        }
        selected.extend(self.call_source_nodes(&ordinary, CallTraversal::Transitive, max_depth));
        selected
    }

    fn walk_with_mock_boundaries(
        &self,
        roots: &[NodeId],
        max_depth: Option<usize>,
        boundaries: &RootMockBoundaries,
        loads: &ComponentLoads,
    ) -> FxHashSet<NodeId> {
        let mut nodes = fx_set();
        let mut loaded = fx_set();
        let mut queue: VecDeque<_> = roots
            .iter()
            .chain(&boundaries.factories)
            .map(|node| (node, 0usize, true))
            .collect();
        let cap = max_depth.unwrap_or(usize::MAX);
        let edges = self.traversal_edges();
        // Zero-cost imports precede the next call layer. Settle nodes on pop:
        // the same module may already be queued by a longer path.
        while let Some((node, depth, active)) = queue.pop_front() {
            if node
                .as_file()
                .is_some_and(|file| boundaries.blocked.contains(file))
            {
                continue;
            }
            if !loads.owners.is_empty() && loaded.insert(node) {
                self.relay_component_loads(loads, node, |target, runs| {
                    queue.push_front((target, depth, runs));
                });
            }
            if !active || !nodes.insert(node.clone()) || depth >= cap.saturating_sub(1) {
                continue;
            }
            if let Some(neighbors) = edges.forward_neighbors(node) {
                for (neighbor, kind) in neighbors {
                    if *kind == EdgeKind::Call {
                        queue.push_back((neighbor, depth + 1, true));
                    }
                }
            }
        }
        nodes
    }
}

impl DepGraph {
    #[doc(hidden)]
    pub fn runtime_import_sources_with_root_mocks(
        &self,
        roots: &[NodeId],
        max_depth: Option<usize>,
    ) -> std::collections::BTreeSet<PathBuf> {
        self.import_sources_with_projection(roots, max_depth, None)
    }

    #[doc(hidden)]
    pub fn import_sources_with_projection(
        &self,
        roots: &[NodeId],
        max_depth: Option<usize>,
        runtime: Option<&TestRuntimeEdges>,
    ) -> std::collections::BTreeSet<PathBuf> {
        self.import_sources_excluding(roots, max_depth, runtime, &[])
    }

    #[doc(hidden)]
    pub fn import_sources_excluding(
        &self,
        roots: &[NodeId],
        max_depth: Option<usize>,
        runtime: Option<&TestRuntimeEdges>,
        preloaded_mocks: &[PathBuf],
    ) -> std::collections::BTreeSet<PathBuf> {
        let mut groups: FxHashMap<Vec<&Path>, Vec<NodeId>> = fx_map();
        for root in roots {
            let Some(file) = root.as_file() else { continue };
            let mut blocked: Vec<_> = preloaded_mocks.iter().map(PathBuf::as_path).collect();
            if let Some(boundaries) = self.root_mock_boundaries.get(file) {
                blocked.extend(boundaries.blocked.iter().map(PathBuf::as_path));
                if let Some(overlay) = runtime {
                    for (target, name) in &boundaries.specifiers {
                        if boundaries.blocked.contains(target) {
                            blocked.extend(overlay.entries_for(target, name));
                        }
                    }
                }
            }
            blocked.sort_unstable();
            groups.entry(blocked).or_default().push(NodeId::file(file));
        }
        let observer = crate::diagnostics::current();
        groups
            .into_par_iter()
            .map(|(blocked, roots)| {
                let mut files = std::collections::BTreeSet::new();
                let blocked: FxHashSet<_> = blocked.into_iter().collect();
                let edges = runtime.map(|projection| self.test_runtime_edges(Some(projection)));
                let mut seen = fx_set();
                let mut queue = VecDeque::new();
                for node in roots {
                    if !node.as_file().is_some_and(|file| blocked.contains(file))
                        && seen.insert(node.clone())
                    {
                        queue.push_back((node, 0usize));
                    }
                }
                while let Some((node, depth)) = queue.pop_front() {
                    let Some(file) = node.as_file() else { continue };
                    if let Some(observer) = &observer {
                        observer.increment("graph.runtime_import_visits", 1);
                    }
                    files.insert(file.to_path_buf());
                    if max_depth.is_some_and(|cap| depth >= cap.saturating_sub(1)) {
                        continue;
                    }
                    let neighbors = match &edges {
                        Some(edges) => edges.forward_neighbors(&node),
                        None => self.dependencies_of_node(&node),
                    };
                    if let Some(neighbors) = neighbors {
                        for (node, kind) in neighbors {
                            if component_loads::runtime_import(node, *kind)
                                && !node.as_file().is_some_and(|file| blocked.contains(file))
                                && seen.insert(node.clone())
                            {
                                queue.push_back((node.clone(), depth + 1));
                            }
                        }
                    }
                }
                files
            })
            .reduce(std::collections::BTreeSet::new, |mut files, group| {
                files.extend(group);
                files
            })
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "root_mocks_walk_tests.rs"]
mod runtime_import_walk_tests;
