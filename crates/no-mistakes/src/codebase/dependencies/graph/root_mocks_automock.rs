impl DepGraph {
    fn root_automock_manual_factories(
        &self,
        inputs: &GraphEdgeBuildInputs<'_>,
        target: &Path,
    ) -> Option<Vec<NodeId>> {
        let candidates: Vec<_> = inputs
            .graph_files
            .adjacent_manual_mocks(target)
            .map(CallRoot::File)
            .collect();
        (!candidates.is_empty()).then(|| self.expand_call_roots(&candidates))
    }
}

impl GraphFiles {
    fn adjacent_manual_mocks<'a>(&'a self, target: &Path) -> impl Iterator<Item = PathBuf> + 'a {
        let base = target
            .parent()
            .zip(target.file_name())
            .map(|(dir, name)| dir.join("__mocks__").join(name));
        crate::codebase::ts_source::TS_JS_EXTENSIONS
            .iter()
            .filter_map(move |extension| base.as_ref().map(|path| path.with_extension(extension)))
            .filter(|path| self.contains_visible(path))
    }

    /// Keep the scoped test closure and canonical test graph on the same mock candidates.
    pub fn manual_mock_targets(
        &self,
        file: &crate::codebase::ts_source::facts::TsFileFacts,
        resolve: impl Fn(&str) -> Option<PathBuf>,
    ) -> Vec<PathBuf> {
        file.manual_mock_specifiers
            .iter()
            .filter_map(|specifier| resolve(specifier))
            .filter_map(|target| {
                // Runner-specific extension precedence cannot be inferred from inventory order.
                let mut candidates = self.adjacent_manual_mocks(&target);
                let only = candidates.next()?;
                candidates.next().is_none().then_some(only)
            })
            .collect()
    }
}

fn manual_mock_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
) -> Vec<Edge> {
    let files = inputs.graph_files;
    let interner = &inputs.interner;
    files
        .indexable()
        .par_iter()
        .flat_map_iter(|path| {
            let mut edges = Vec::new();
            let Some(file) = facts.get_ts_facts(path) else {
                return edges;
            };
            for mock in
                files.manual_mock_targets(file, |specifier| resolver.resolve(specifier, path))
            {
                edges.push((
                    NodeId::file_in(interner, path),
                    NodeId::file_in(interner, &mock),
                    EdgeKind::Resource,
                ));
            }
            edges
        })
        .collect()
}
