struct TemplatePathIndex<'a> {
    graph_files: &'a GraphFiles,
    visible: OnceLock<Vec<String>>,
    indexable: OnceLock<Vec<String>>,
}

impl<'a> TemplatePathIndex<'a> {
    fn new(graph_files: &'a GraphFiles) -> Self {
        Self {
            graph_files,
            visible: OnceLock::new(),
            indexable: OnceLock::new(),
        }
    }

    fn visible_paths(&self) -> &[String] {
        self.visible.get_or_init(|| {
            let mut paths: Vec<String> = self
                .graph_files
                .iter_visible()
                .map(|path| normalized_slash_path(path))
                .collect();
            paths.sort_unstable();
            paths.dedup();
            paths
        })
    }

    fn indexable_paths(&self) -> &[String] {
        self.indexable.get_or_init(|| {
            let mut paths: Vec<String> = self
                .graph_files
                .indexable()
                .iter()
                .map(|path| normalized_slash_path(path))
                .collect();
            paths.sort_unstable();
            paths.dedup();
            paths
        })
    }

    fn has_visible_prefix(&self, prefix: &str, exclude: &str) -> bool {
        has_sorted_prefix(self.visible_paths(), prefix, exclude)
    }

    fn has_indexable_prefix(&self, prefix: &str, exclude: &str) -> bool {
        has_sorted_prefix(self.indexable_paths(), prefix, exclude)
    }
}

fn has_sorted_prefix(paths: &[String], prefix: &str, exclude: &str) -> bool {
    let start = paths.partition_point(|path| path.as_str() < prefix);
    paths[start..]
        .iter()
        .take_while(|path| path.starts_with(prefix))
        .any(|path| path.as_str() != exclude)
}

impl TemplatePathIndex<'_> {
    // A computed load never proves an import. Keep conditioned matches in
    // the same plan-only edge set as uncertain literal imports.
    fn conditioned_template_targets(
        &self,
        importer: &Path,
        prefix: &str,
        kind: ImportKind,
        resolver: &dyn ImportResolution,
        workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    ) -> Vec<&Path> {
        let possible = resolver.possible_custom_conditions(importer);
        let confirmed = resolver.custom_conditions(importer);
        let mut targets = Vec::new();
        if possible.is_empty() && confirmed.is_empty() {
            return targets;
        }
        let load = WorkspaceLoadKind::from(kind);
        let probe = format!("{prefix}{TEMPLATE_PROBE}");
        let alternate = (!possible.is_empty()).then_some(possible);
        for conditions in std::iter::once(confirmed).chain(alternate) {
            let wildcard = workspace
                .named_paths_for_load(&probe, importer, load, conditions)
                .into_iter()
                .filter_map(|path| strip_template_probe(&path));
            let named = workspace
                .named_prefix_paths(prefix, importer, load, conditions)
                .into_iter()
                .map(|(path, is_dir, _)| slash_prefix(&path, is_dir));
            for mapped in wildcard.chain(named) {
                let paths = self.visible_paths();
                let start = paths.partition_point(|path| path < &mapped);
                targets.extend(
                    paths[start..]
                        .iter()
                        .take_while(|path| path.starts_with(&mapped))
                        .map(Path::new)
                        .filter(|path| *path != importer),
                );
            }
        }
        targets.sort_unstable();
        targets.dedup();
        targets
    }
}
