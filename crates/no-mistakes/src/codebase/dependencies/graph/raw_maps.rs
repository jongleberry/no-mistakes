/// Construct a graph directly from pre-built maps for tests.
#[doc(hidden)]
pub fn from_raw_maps(
    root: PathBuf,
    forward: HashMap<PathBuf, Vec<PathBuf>>,
    reverse: HashMap<PathBuf, Vec<PathBuf>>,
) -> DepGraph {
    let import_edges = |paths: HashMap<PathBuf, Vec<PathBuf>>| -> EdgeMap {
        paths
            .into_iter()
            .map(|(file, targets)| {
                let imports = targets
                    .into_iter()
                    .map(|target| (NodeId::file(target), EdgeKind::Import))
                    .collect();
                (NodeId::file(file), imports)
            })
            .collect()
    };
    from_edge_maps(root, import_edges(forward), import_edges(reverse))
}

/// Construct a graph directly from typed edge maps for tests that need non-File nodes.
#[doc(hidden)]
pub fn from_typed_maps(root: PathBuf, forward: EdgeMap, reverse: EdgeMap) -> DepGraph {
    from_edge_maps(root, forward, reverse)
}

fn from_edge_maps(root: PathBuf, forward: EdgeMap, reverse: EdgeMap) -> DepGraph {
    let mut canonical_forward = forward
        .keys()
        .cloned()
        .map(|node| (node, Vec::new()))
        .collect::<EdgeMap>();
    let mut edges = forward
        .into_iter()
        .flat_map(|(from, adjacent)| {
            adjacent
                .into_iter()
                .map(move |(to, kind)| (from.clone(), to, kind))
        })
        .collect::<HashSet<_>>();
    edges.extend(reverse.into_iter().flat_map(|(to, adjacent)| {
        adjacent
            .into_iter()
            .map(move |(from, kind)| (from, to.clone(), kind))
    }));
    for (from, to, kind) in edges {
        canonical_forward.entry(from).or_default().push((to, kind));
    }
    DepGraph::from_edge_index(root, edge_index_from_forward_map(canonical_forward))
}

impl DepGraph {
    #[doc(hidden)]
    pub fn without_class_ancestry_metadata(mut self) -> Self {
        self.class_ancestry = Default::default();
        self
    }

    #[doc(hidden)]
    pub fn with_sorted_call_sites(mut self, sites: Vec<ResolvedCallSite>) -> Self {
        self.call_sites_by_file = index_sorted_call_sites_by_file(&sites);
        self.resolved_call_sites = sites;
        self
    }

    #[doc(hidden)]
    pub fn insert_import_target(
        &mut self,
        importer: &Path,
        specifier: impl Into<String>,
        target: ImportTarget,
    ) {
        merge_import_target_for_kind(
            &mut self.import_targets,
            Arc::from(importer),
            Arc::from(specifier.into()),
            ImportKind::Static,
            target,
            true,
        );
    }
}
