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
    let forward = import_edges(forward);
    let reverse = import_edges(reverse);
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

/// Construct a graph directly from typed edge maps for tests that need non-File nodes.
#[doc(hidden)]
pub fn from_typed_maps(root: PathBuf, forward: EdgeMap, reverse: EdgeMap) -> DepGraph {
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
