type RustDepMap = FxHashMap<NodeId, (usize, Vec<EdgeKind>)>;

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
        let walk = RustSymbolWalk {
            reverse: self.traversal_edges().reverse_view(),
            max_depth,
            allowed,
            excluded,
            rust_facts,
        };
        let (users, mut barrels) = walk.collect_users(roots);
        barrels.retain(|node, _| !users.contains_key(node));
        walk.expand_onward(users, barrels)
    }
}

struct RustSymbolWalk<'a> {
    reverse: crate::edge_index::TraversalEdges<'a, NodeId, EdgeKind>,
    max_depth: Option<usize>,
    allowed: Option<&'a HashSet<EdgeKind>>,
    excluded: &'a HashSet<PathBuf>,
    rust_facts: &'a LangFactMap,
}

impl RustSymbolWalk<'_> {
    fn collect_users(&self, roots: &[NodeId]) -> (RustDepMap, RustDepMap) {
        let (mut users, mut barrels): (RustDepMap, RustDepMap) = (fx_map(), fx_map());
        let mut visited_syms: FxHashSet<(Arc<Path>, Arc<str>)> = fx_set();
        let mut queue: VecDeque<(NodeId, usize)> = VecDeque::new();
        for root in normalize_nodes(roots) {
            self.push_root(root, &mut visited_syms, &mut queue);
        }
        while let Some((node, depth)) = queue.pop_front() {
            if self.max_depth.is_some_and(|max| depth >= max) {
                continue;
            }
            let sym_info = match &node {
                NodeId::Symbol { file, symbol, .. } => Some((file.as_ref(), symbol.as_ref())),
                _ => None,
            };
            for (neighbor, kind) in self
                .reverse
                .reverse_neighbors(&node)
                .into_iter()
                .flatten()
            {
                if !self.allowed.is_none_or(|a| a.contains(kind))
                    || excluded_node(neighbor, self.excluded)
                {
                    continue;
                }
                if self.follow_pure_barrel(
                    sym_info,
                    neighbor,
                    depth + 1,
                    *kind,
                    &mut barrels,
                    &mut visited_syms,
                    &mut queue,
                ) {
                    continue;
                }
                record_rust_dep(&mut users, neighbor.clone(), depth + 1, *kind);
            }
        }
        (users, barrels)
    }

    fn push_root(
        &self,
        root: NodeId,
        visited_syms: &mut FxHashSet<(Arc<Path>, Arc<str>)>,
        queue: &mut VecDeque<(NodeId, usize)>,
    ) {
        if excluded_node(&root, self.excluded) {
            return;
        }
        if let NodeId::Symbol { file, symbol, .. } = &root {
            if !visited_syms.insert((file.clone_arc(), symbol.clone_arc())) {
                return;
            }
        }
        queue.push_back((root, 0));
    }

    #[expect(clippy::too_many_arguments, reason = "internal traversal helper")]
    fn follow_pure_barrel(
        &self,
        sym_info: Option<(&Path, &str)>,
        neighbor: &NodeId,
        depth: usize,
        kind: EdgeKind,
        barrels: &mut RustDepMap,
        visited_syms: &mut FxHashSet<(Arc<Path>, Arc<str>)>,
        queue: &mut VecDeque<(NodeId, usize)>,
    ) -> bool {
        let (Some((sym_file, sym_name)), NodeId::File(n_file)) = (sym_info, neighbor) else {
            return false;
        };
        if n_file.as_ref() == sym_file {
            return true;
        }
        let aliases: Vec<&str> = self
            .rust_facts
            .rust_members
            .get(n_file.as_ref())
            .map(|m| m.pure_reexport_aliases(sym_file, sym_name).collect())
            .unwrap_or_default();
        if aliases.is_empty() {
            return false;
        }
        record_rust_dep(barrels, neighbor.clone(), depth, kind);
        for alias in aliases {
            let arc_alias = intern_node_str(alias);
            if visited_syms.insert((n_file.clone_arc(), Arc::clone(&arc_alias))) {
                queue.push_back((NodeId::symbol(n_file.as_ref(), alias), depth));
            }
        }
        true
    }
}

include!("rust_symbol_dependents_edge.rs");
