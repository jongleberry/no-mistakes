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
