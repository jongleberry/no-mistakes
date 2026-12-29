use super::{
    BTreeMap, Catalog, ConfiguredSetups, Cuts, DepGraph, NodeId, Path, PathBuf,
    PreparedVitestProjectCatalog, Resolution,
};
type Group = (ConfiguredSetups, Vec<NodeId>, Vec<PathBuf>, Cuts);
impl Catalog {
    pub(in super::super) fn groups(
        &self,
        root: &Path,
        vitest: Option<&PreparedVitestProjectCatalog>,
        graph: &DepGraph,
        resolution: &Resolution<'_>,
        graph_files: &[PathBuf],
        (mut roots, mut files): (Vec<(PathBuf, NodeId)>, Vec<PathBuf>),
    ) -> Vec<Group> {
        let mut groups = Vec::new();
        let mut by_file = BTreeMap::<PathBuf, Vec<NodeId>>::new();
        roots.retain(|(file, node)| {
            if self.executions.contains_key(file) {
                by_file.entry(file.clone()).or_default().push(node.clone());
                false
            } else {
                true
            }
        });
        // Batch plain tests. Each distinct preload or replacement context
        // needs a separate projection of the canonical call graph.
        let mut batches = BTreeMap::<_, Vec<PathBuf>>::new();
        files.retain(|file| {
            let Some(executions) = self.executions.get(file) else {
                return true;
            };
            for cuts in executions {
                // Only some tests may reach an uncertain preload target via a helper.
                let isolated = (!cuts.opaque.is_empty()
                    || !cuts.conditional.is_empty()
                    || !cuts.replacements.is_empty()
                    || !cuts.sites.is_empty())
                .then(|| file.clone());
                batches
                    .entry((isolated, cuts.clone()))
                    .or_default()
                    .push(file.clone());
            }
            false
        });
        for ((_, cuts), files) in batches {
            let nodes = files
                .iter()
                .flat_map(|file| by_file.get(file).into_iter().flatten().cloned())
                .collect();
            groups.push((ConfiguredSetups::new(root, None, &[]), nodes, files, cuts));
        }
        if !files.is_empty() {
            let selected = ConfiguredSetups::new(root, vitest, &files);
            groups.extend(
                selected
                    .groups(graph, resolution, graph_files, roots, files)
                    .into_iter()
                    .map(|(setups, nodes, files)| (setups, nodes, files, Cuts::default())),
            );
        }
        groups
    }
}
