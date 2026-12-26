impl DepGraph {
    /// Reverse traversal for Rust `file#symbol` roots that follows pure `pub use`
    /// barrels through their symbol nodes instead of widening to unrelated
    /// importers of the barrel file, and omits structural `rust-mod`/`rust-package`
    /// edges from onward file-level expansion.
    pub(crate) fn dependents_of_rust_symbols(
        &self,
        roots: &[NodeId],
        max_depth: Option<usize>,
        allowed: Option<&HashSet<EdgeKind>>,
        excluded: &HashSet<PathBuf>,
        rust_facts: &LangFactMap,
    ) -> Vec<NodeEntry> {
        if max_depth == Some(0) {
            return Vec::new();
        }
        let reverse = self.traversal_edges().reverse_view();
        let mut users: FxHashMap<NodeId, (usize, Vec<EdgeKind>)> = fx_map();
        let mut barrels: FxHashMap<NodeId, (usize, Vec<EdgeKind>)> = fx_map();
        let mut visited_syms: FxHashSet<(Arc<Path>, Arc<str>)> = fx_set();
        let mut queue: VecDeque<(NodeId, usize)> = VecDeque::new();
        for root in normalize_nodes(roots) {
            if excluded_node(&root, excluded) {
                continue;
            }
            if let NodeId::Symbol { file, symbol, .. } = &root {
                if visited_syms.insert((file.clone_arc(), symbol.clone_arc())) {
                    queue.push_back((root, 0));
                }
            } else {
                queue.push_back((root, 0));
            }
        }
        while let Some((node, depth)) = queue.pop_front() {
            if max_depth.is_some_and(|max| depth >= max) {
                continue;
            }
            let sym_info = match &node {
                NodeId::Symbol { file, symbol, .. } => Some((file.as_ref(), symbol.as_ref())),
                _ => None,
            };
            for (neighbor, kind) in reverse.reverse_neighbors(&node).into_iter().flatten() {
                if !allowed.is_none_or(|a| a.contains(kind)) || excluded_node(neighbor, excluded) {
                    continue;
                }
                if let (Some((sym_file, sym_name)), NodeId::File(n_file)) = (sym_info, neighbor) {
                    if n_file.as_ref() == sym_file {
                        continue;
                    }
                    let aliases: Vec<&str> = rust_facts
                        .rust_members
                        .get(n_file.as_ref())
                        .map(|m| m.pure_reexport_aliases(sym_file, sym_name).collect())
                        .unwrap_or_default();
                    if !aliases.is_empty() {
                        record_rust_dep(&mut barrels, neighbor.clone(), depth + 1, *kind);
                        for alias in aliases {
                            let arc_alias = intern_node_str(alias);
                            if visited_syms.insert((n_file.clone_arc(), Arc::clone(&arc_alias))) {
                                queue
                                    .push_back((NodeId::symbol(n_file.as_ref(), alias), depth + 1));
                            }
                        }
                        continue;
                    }
                }
                record_rust_dep(&mut users, neighbor.clone(), depth + 1, *kind);
            }
        }
        barrels.retain(|node, _| !users.contains_key(node));

        let mut merged: FxHashMap<NodeId, NodeEntry> = fx_map();
        let mut onward_queue: VecDeque<(NodeId, usize)> = VecDeque::new();
        let mut onward_visited: FxHashMap<NodeId, usize> = fx_map();
        for (node, (depth, via)) in barrels {
            merged.insert(node.clone(), NodeEntry { node, depth, via });
        }
        let mut user_seeds: Vec<_> = users.into_iter().collect();
        user_seeds.sort_by(|a, b| (a.1 .0, &a.0).cmp(&(b.1 .0, &b.0)));
        for (node, (depth, via)) in user_seeds {
            onward_visited.insert(node.clone(), depth);
            onward_queue.push_back((node.clone(), depth));
            merged.insert(node.clone(), NodeEntry { node, depth, via });
        }
        while let Some((node, depth)) = onward_queue.pop_front() {
            if max_depth.is_some_and(|max| depth >= max) {
                continue;
            }
            for (neighbor, kind) in reverse.reverse_neighbors(&node).into_iter().flatten() {
                if matches!(kind, EdgeKind::RustMod | EdgeKind::RustPackage)
                    || !allowed.is_none_or(|a| a.contains(kind))
                    || excluded_node(neighbor, excluded)
                    || !rust_onward_edge_allowed(rust_facts, neighbor, &node, *kind)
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
                };
                merge_symbol_dependent(&mut merged, entry);
            }
        }
        let mut entries: Vec<_> = merged.into_values().collect();
        entries.sort_by(|a, b| (a.depth, &a.node).cmp(&(b.depth, &b.node)));
        entries
    }
}

fn record_rust_dep(
    map: &mut FxHashMap<NodeId, (usize, Vec<EdgeKind>)>,
    node: NodeId,
    depth: usize,
    kind: EdgeKind,
) {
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
