struct StarReexportCandidate {
    target: PathBuf,
    symbol: String,
    export_key: StarExportKey,
    kind: EdgeKind,
    direct_star_targets: Vec<PathBuf>,
    via_barrels: Vec<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct StarReexportKind {
    export_is_type_only: bool,
    source_kind: EdgeKind,
}

type StarReexportVisitKey = (
    PathBuf,
    StarReexportKind,
    Vec<(String, StarExportNamespace)>,
);

#[derive(Clone, PartialEq, Eq, Hash)]
struct StarLeafKey {
    target: PathBuf,
    symbol: String,
    export_key: StarExportKey,
    kind: EdgeKind,
}

#[derive(Default)]
struct StarReexportWalk {
    // Selector provenance records even cyclic routes. An ordinary symbol hop
    // must supply the binding without returning to the exporting file.
    collect_provenance: bool,
    nodes: Vec<PathBuf>,
    parents: Vec<Vec<usize>>,
    visited: HashMap<StarReexportVisitKey, usize>,
    leaf_order: Vec<StarLeafKey>,
    leaf_emitters: HashMap<StarLeafKey, Vec<usize>>,
}

impl StarReexportWalk {
    fn new(collect_provenance: bool) -> Self {
        Self {
            collect_provenance,
            ..Self::default()
        }
    }

    fn intern_state(&mut self, key: StarReexportVisitKey) -> (usize, bool) {
        if let Some(&idx) = self.visited.get(&key) {
            return (idx, false);
        }
        let idx = self.nodes.len();
        self.nodes.push(key.0.clone());
        self.parents.push(Vec::new());
        self.visited.insert(key, idx);
        (idx, true)
    }

    fn record_leaf(&mut self, emitter: usize, leaf: StarLeafKey) {
        self.leaf_emitters
            .entry(leaf.clone())
            .or_insert_with(|| {
                self.leaf_order.push(leaf);
                Vec::new()
            })
            .push(emitter);
    }

    fn into_candidates(mut self, direct_target: &Path) -> Vec<StarReexportCandidate> {
        let mut ancestor_cache: HashMap<usize, Vec<PathBuf>> = HashMap::new();
        let mut candidates = Vec::with_capacity(self.leaf_order.len());
        for leaf in self.leaf_order {
            let emitters = self
                .leaf_emitters
                .remove(&leaf)
                .expect("leaf order matches emitter map");
            let mut via_barrels = Vec::new();
            for emitter in emitters {
                via_barrels.extend(
                    star_ancestor_paths(&self.nodes, &self.parents, emitter, &mut ancestor_cache)
                        .iter()
                        .cloned(),
                );
            }
            via_barrels.sort();
            via_barrels.dedup();
            candidates.push(StarReexportCandidate {
                target: leaf.target,
                symbol: leaf.symbol,
                export_key: leaf.export_key,
                kind: leaf.kind,
                direct_star_targets: vec![direct_target.to_path_buf()],
                via_barrels,
            });
        }
        candidates
    }
}

fn star_ancestor_paths<'a>(
    nodes: &[PathBuf],
    parents: &[Vec<usize>],
    emitter: usize,
    cache: &'a mut HashMap<usize, Vec<PathBuf>>,
) -> &'a [PathBuf] {
    cache.entry(emitter).or_insert_with(|| {
        let mut seen = vec![false; nodes.len()];
        let mut stack = parents[emitter].clone();
        let mut paths = Vec::new();
        while let Some(node) = stack.pop() {
            if seen[node] {
                continue;
            }
            seen[node] = true;
            paths.push(nodes[node].clone());
            stack.extend_from_slice(&parents[node]);
        }
        paths.sort();
        paths.dedup();
        paths
    })
}

#[derive(Default)]
struct StarReexportProvenance {
    relays: FxHashSet<(FileNode, FileNode)>,
    intermediates: FxHashSet<(FileNode, NodeId)>,
}

fn push_star_reexport_candidate_edges(
    inputs: &ExportEdgeInputs<'_>,
    candidate: StarReexportCandidate,
    edges: &mut Vec<Edge>,
    provenance: Option<&mut StarReexportProvenance>,
) {
    let interner = inputs.interner;
    let export_symbol = NodeId::symbol_in(interner, inputs.path, candidate.symbol.clone());
    if let Some(provenance) = provenance {
        let barrel = FileNode::new(interner.intern_path(inputs.path));
        for direct in &candidate.direct_star_targets {
            if is_indexable(direct) {
                provenance
                    .relays
                    .insert((barrel.clone(), FileNode::new(interner.intern_path(direct))));
            }
        }
        for intermediate in &candidate.via_barrels {
            provenance.intermediates.insert((
                FileNode::new(interner.intern_path(intermediate)),
                export_symbol.clone(),
            ));
        }
    } else {
        // The selector projection records intermediates above. The ordinary
        // symbol walk also needs the immediate hop when it starts mid-chain.
        for direct in candidate.direct_star_targets {
            if direct != candidate.target {
                edges.push((
                    export_symbol.clone(),
                    NodeId::symbol_in(interner, direct, &candidate.symbol),
                    candidate.kind,
                ));
            }
        }
    }
    edges.push((
        NodeId::file_in(interner, inputs.path),
        export_symbol.clone(),
        candidate.kind,
    ));
    edges.push((
        export_symbol,
        NodeId::symbol_in(interner, candidate.target, candidate.symbol),
        candidate.kind,
    ));
}
