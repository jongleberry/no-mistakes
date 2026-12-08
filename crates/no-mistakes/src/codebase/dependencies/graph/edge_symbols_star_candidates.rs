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

#[derive(Clone)]
struct CachedStarLeaf {
    target: PathBuf,
    symbol: String,
    export_key: StarExportKey,
    kind: EdgeKind,
    nested_via: Vec<PathBuf>,
}

struct StarReexportWalk<'a> {
    direct_target: &'a Path,
    candidates: Vec<StarReexportCandidate>,
    active: HashSet<StarReexportVisitKey>,
    cache: HashMap<StarReexportVisitKey, Vec<CachedStarLeaf>>,
}

impl<'a> StarReexportWalk<'a> {
    fn new(direct_target: &'a Path) -> Self {
        Self {
            direct_target,
            candidates: Vec::new(),
            active: HashSet::new(),
            cache: HashMap::new(),
        }
    }

    fn emit_leaves(&mut self, leaves: &[CachedStarLeaf]) {
        for leaf in leaves {
            self.candidates.push(StarReexportCandidate {
                target: leaf.target.clone(),
                symbol: leaf.symbol.clone(),
                export_key: leaf.export_key.clone(),
                kind: leaf.kind,
                direct_star_targets: vec![self.direct_target.to_path_buf()],
                via_barrels: leaf.nested_via.clone(),
            });
        }
    }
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
