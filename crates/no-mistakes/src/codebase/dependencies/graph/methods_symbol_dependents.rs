/// Files that import a symbol, directly or through barrels.
#[derive(Default)]
struct SymbolImporters {
    /// Files that may use the symbol, so all their dependents are affected.
    users: FxHashMap<NodeId, Vec<EdgeKind>>,
    roles: FxHashMap<NodeId, ImportRoles>,
    /// Files that only re-export it, so importers of another name are not.
    barrels: FxHashMap<NodeId, Vec<EdgeKind>>,
}

include!("language_symbol_users.rs");

impl DepGraph {
    /// Find symbol importers while pruning excluded importers and reverse bridges.
    pub(crate) fn dependents_of_symbol_excluding_files(
        &self,
        file: &Path,
        symbol: &str,
        max_depth: Option<usize>,
        allowed: Option<&HashSet<EdgeKind>>,
        symbol_index: &SymbolIndex,
        excluded: &HashSet<PathBuf>,
    ) -> Vec<NodeEntry> {
        if max_depth == Some(0) {
            return Vec::new();
        }
        let mut direct = self.symbol_importers(file, symbol, allowed, symbol_index, excluded);
        self.add_language_users(file, symbol, allowed, excluded, &mut direct);
        let reverse = self.traversal_edges().reverse_view();
        let queue_job = NodeId::queue_job(file, symbol);
        let mut queue_jobs = self.named_queue_jobs(file, symbol);
        queue_jobs.extend(reverse.contains_reverse(&queue_job).then_some(queue_job));
        for queue_job in queue_jobs {
            direct.users.insert(queue_job, vec![EdgeKind::Import]);
        }
        direct.barrels.retain(|node, _| !direct.users.contains_key(node));
        let onward = self.barrel_dependents(&mut direct, allowed, symbol_index, excluded);

        let mut entries = fx_map();
        for (starts, depth) in [(&direct.users, 1), (&direct.barrels, 1), (&onward, 2)] {
            if max_depth.is_some_and(|max| depth > max) { continue; }
            for (node, via) in starts {
                let roles = direct.roles.get(node).copied().unwrap_or_default();
                merge_symbol_dependent(&mut entries, NodeEntry { node: node.clone(), depth, via: via.clone(), roles, uncertain: false });
            }
        }
        for (starts, depth) in [(&direct.users, 1), (&onward, 2)] {
            let mut starts: Vec<NodeId> = starts.keys().cloned().collect();
            starts.sort();
            let remaining = max_depth.map(|max| max.saturating_sub(depth));
            let reached = self.isolating_builds(true, |scope| {
                let role_view = EdgeRoleView::reverse(self).scoped(scope);
                bfs_excluding_files(&starts, reverse, remaining, allowed, excluded, Some(role_view))
            });
            for mut entry in reached {
                entry.depth += depth;
                merge_symbol_dependent(&mut entries, entry);
            }
        }
        self.add_angular_replacement_symbol_dependents(
            file, symbol, max_depth, allowed, symbol_index, excluded, &mut entries,
        );
        let mut entries: Vec<_> = entries.into_values().collect();
        entries.sort_by(|a, b| (a.depth, &a.node).cmp(&(b.depth, &b.node)));
        entries
    }

    fn symbol_importers(
        &self,
        file: &Path,
        symbol: &str,
        allowed: Option<&HashSet<EdgeKind>>,
        symbol_index: &SymbolIndex,
        excluded: &HashSet<PathBuf>,
    ) -> SymbolImporters {
        let mut found = SymbolImporters::default();
        let mut named_users: FxHashSet<NodeId> = fx_set();
        let mut visited: FxHashSet<(Arc<Path>, Arc<str>)> = fx_set();
        let mut queue: VecDeque<(Arc<Path>, Arc<str>)> = VecDeque::new();
        let start = (intern_node_path(file), intern_node_str(symbol));
        push_unvisited_symbol_pair(&mut visited, &mut queue, start);
        let kept = |file: &Arc<Path>| !excluded.contains(file.as_ref());
        while let Some((source, name)) = queue.pop_front() {
            let source_node = NodeId::file(&source);
            let roles = EdgeRoleView::reverse(self);
            let named = symbol_index.importers_of(&source, &name);
            for (importer, local, is_reexport) in named.into_iter().flatten() {
                if !kept(importer) {
                    continue;
                }
                let node = NodeId::file(importer.as_ref());
                roles.record(&mut found.roles, &source_node, &node, EdgeKind::Import);
                if *is_reexport {
                    add_via_kind_to(found.barrels.entry(node).or_default(), EdgeKind::Import);
                    let pair = (Arc::clone(importer), Arc::clone(local));
                    push_unvisited_symbol_pair(&mut visited, &mut queue, pair);
                } else {
                    named_users.insert(node);
                }
            }
            for (reader, kind) in symbol_index.readers_of(&source, &name) {
                if let Some(via) = followed_import(kind, allowed).filter(|_| kept(reader)) {
                    let node = NodeId::file(reader.as_ref());
                    roles.record(&mut found.roles, &source_node, &node, via);
                    add_via_kind_to(found.users.entry(node).or_default(), via);
                }
            }
            for (barrel, exported, kind) in symbol_index.star_barrels_of(&source, &name) {
                // The relationship narrows the importers. A barrel only passes the
                // symbol on, so it is followed like a named re-export.
                if kept(barrel) {
                    let via = followed_import(kind, allowed).unwrap_or(kind);
                    let node = NodeId::file(barrel.as_ref());
                    roles.record(&mut found.roles, &source_node, &node, via);
                    add_via_kind_to(found.barrels.entry(node).or_default(), via);
                    let pair = (Arc::clone(barrel), Arc::clone(exported));
                    push_unvisited_symbol_pair(&mut visited, &mut queue, pair);
                }
            }
        }
        let named_users = named_users.into_iter();
        found.users.extend(named_users.map(|node| (node, vec![EdgeKind::Import])));
        found
    }

    /// Dependents of the barrels, without the files known to import only
    /// other names from them.
    fn barrel_dependents(
        &self,
        direct: &mut SymbolImporters,
        allowed: Option<&HashSet<EdgeKind>>,
        symbol_index: &SymbolIndex,
        excluded: &HashSet<PathBuf>,
    ) -> FxHashMap<NodeId, Vec<EdgeKind>> {
        let mut onward: FxHashMap<NodeId, Vec<EdgeKind>> = fx_map();
        let reverse = self.traversal_edges().reverse_view();
        for barrel in direct.barrels.keys() {
            let known = barrel
                .as_file()
                .map(|file| symbol_index.known_importers(file))
                .unwrap_or_default();
            for (node, kind) in reverse.reverse_neighbors(barrel).into_iter().flatten() {
                let other_name =
                    is_module_import(*kind) && node.as_file().is_some_and(|f| known.contains(f));
                if other_name
                    || excluded_node(node, excluded)
                    || !allowed.is_none_or(|kinds| kinds.contains(kind))
                    || direct.users.contains_key(node)
                    || direct.barrels.contains_key(node)
                {
                    continue;
                }
                EdgeRoleView::reverse(self).record(&mut direct.roles, barrel, node, *kind);
                add_via_kind_to(onward.entry(node.clone()).or_default(), *kind);
            }
        }
        onward
    }
}

include!("symbol_import_kinds.rs");
include!("methods_symbol_dependents_angular.rs");

/// Keeps the shortest depth. An importer of the symbol itself (depth 1) keeps
/// only the relationship that carries the symbol.
fn merge_symbol_dependent(entries: &mut FxHashMap<NodeId, NodeEntry>, entry: NodeEntry) {
    match entries.entry(entry.node.clone()) {
        std::collections::hash_map::Entry::Vacant(slot) => {
            slot.insert(entry);
        }
        std::collections::hash_map::Entry::Occupied(mut slot) => {
            let known = slot.get_mut();
            if known.depth > 1 {
                known.depth = known.depth.min(entry.depth);
                for kind in entry.via {
                    add_via_kind_to(&mut known.via, kind);
                }
                known.roles = known.roles.union(entry.roles);
            }
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "methods_symbol_dependents_tests.rs"]
mod methods_symbol_dependents_tests;
