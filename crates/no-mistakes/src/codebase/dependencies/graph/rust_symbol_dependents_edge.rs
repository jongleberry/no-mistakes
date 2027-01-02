impl RustSymbolWalk<'_> {
    fn expand_onward(&self, users: RustDepMap, barrels: RustDepMap) -> Vec<NodeEntry> {
        let mut merged: FxHashMap<NodeId, NodeEntry> = fx_map();
        let mut onward_queue: VecDeque<(NodeId, usize)> = VecDeque::new();
        let mut onward_visited: FxHashMap<NodeId, usize> = fx_map();
        for (node, (depth, via)) in barrels {
            merged.insert(node.clone(), NodeEntry { node, depth, via, roles: ImportRoles::EMPTY, uncertain: false });
        }
        let mut user_seeds: Vec<_> = users.into_iter().collect();
        user_seeds.sort_by(|a, b| (a.1 .0, &a.0).cmp(&(b.1 .0, &b.0)));
        for (node, (depth, via)) in user_seeds {
            onward_visited.insert(node.clone(), depth);
            onward_queue.push_back((node.clone(), depth));
            merged.insert(node.clone(), NodeEntry { node, depth, via, roles: ImportRoles::EMPTY, uncertain: false });
        }
        while let Some((node, depth)) = onward_queue.pop_front() {
            if self.max_depth.is_some_and(|max| depth >= max) {
                continue;
            }
            self.expand_node(
                &node,
                depth,
                &mut onward_visited,
                &mut onward_queue,
                &mut merged,
            );
        }
        let mut entries: Vec<_> = merged.into_values().collect();
        entries.sort_by(|a, b| (a.depth, &a.node).cmp(&(b.depth, &b.node)));
        entries
    }

    fn expand_node(
        &self,
        node: &NodeId,
        depth: usize,
        onward_visited: &mut FxHashMap<NodeId, usize>,
        onward_queue: &mut VecDeque<(NodeId, usize)>,
        merged: &mut FxHashMap<NodeId, NodeEntry>,
    ) {
        for (neighbor, kind) in self.reverse.reverse_neighbors(node).into_iter().flatten() {
            if matches!(kind, EdgeKind::RustMod | EdgeKind::RustPackage)
                || !self.allowed.is_none_or(|a| a.contains(kind))
                || excluded_node(neighbor, self.excluded)
                || !rust_onward_edge_allowed(self.rust_facts, neighbor, node, *kind)
            {
                continue;
            }
            let next_depth = depth + 1;
            let requeue = match onward_visited.get_mut(neighbor) {
                Some(prev) if next_depth > *prev => continue,
                Some(prev) if next_depth == *prev => false,
                Some(prev) => {
                    *prev = next_depth;
                    true
                }
                None => {
                    onward_visited.insert(neighbor.clone(), next_depth);
                    true
                }
            };
            if requeue {
                onward_queue.push_back((neighbor.clone(), next_depth));
            }
            let entry = NodeEntry {
                node: neighbor.clone(),
                depth: next_depth,
                via: vec![*kind],
                roles: ImportRoles::EMPTY,
                uncertain: false,
            };
            merge_symbol_dependent(merged, entry);
        }
    }
}

fn record_rust_dep(map: &mut RustDepMap, node: NodeId, depth: usize, kind: EdgeKind) {
    let slot = map.entry(node).or_insert_with(|| (depth, Vec::new()));
    if depth < slot.0 {
        slot.0 = depth;
    }
    add_via_kind_to(&mut slot.1, kind);
}

fn rust_onward_edge_allowed(
    rust_facts: &LangFactMap,
    caller: &NodeId,
    target: &NodeId,
    kind: EdgeKind,
) -> bool {
    if kind != EdgeKind::RustUse {
        return true;
    }
    let (NodeId::File(src_path), NodeId::File(dst_path)) = (caller, target) else {
        return true;
    };
    let (Some(src_file), Some(dst_file), Some(src_m), Some(dst_m)) = (
        rust_facts.files.get(src_path.as_ref()),
        rust_facts.files.get(dst_path.as_ref()),
        rust_facts.rust_members.get(src_path.as_ref()),
        rust_facts.rust_members.get(dst_path.as_ref()),
    ) else {
        return true;
    };
    if !src_m.mounted || !dst_m.mounted {
        return true;
    }
    let src_pkgs = compiling_packages(EdgeKind::RustUse, rust_facts, src_file, &[]);
    let dst_pkgs = compiling_packages(EdgeKind::RustUse, rust_facts, dst_file, &[]);
    if name_match(rust_facts, src_pkgs.as_deref(), dst_pkgs.as_deref()) == NameMatch::Open {
        return true;
    }
    let dst_buf = dst_path.as_ref();
    src_file
        .resolved_imports
        .iter()
        .any(|p| p.as_path() == dst_buf)
        || src_file
            .named_imports
            .iter()
            .any(|p| p.as_path() == dst_buf)
        || dst_m
            .impl_methods
            .iter()
            .any(|m| src_m.method_calls.contains(m))
        || dst_file
            .declarations
            .iter()
            .any(|d| src_file.capture_lines.contains_key(d) || src_m.has_opaque_ref(d))
}
