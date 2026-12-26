impl DepGraph {
    // The base graph already resolved local mocks. Traverse these edges without
    // materializing project edges recursively or adding a second resource edge.
    fn follow_local_manual_mocks(&self, source: &Path, mut follow: impl FnMut(&Path)) {
        let Some(edges) = self.edges.forward_neighbors(&NodeId::file(source)) else {
            return;
        };
        for (target, kind) in edges {
            if *kind != EdgeKind::Resource {
                continue;
            }
            if let Some(path) = target.as_file().filter(|path| {
                path.parent().and_then(Path::file_name).is_some_and(|dir| dir == "__mocks__")
            }) {
                follow(path);
            }
        }
    }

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
        adjacent_mock_paths(target)
            .into_iter()
            .filter(|path| self.contains_visible(path))
    }

    /// Keep the scoped test closure and canonical test graph on the same mock candidates.
    pub fn manual_mock_targets<T: IntoIterator<Item = PathBuf>>(
        &self,
        file: &crate::codebase::ts_source::facts::TsFileFacts,
        resolve: impl Fn(&str, ImportKind) -> T,
    ) -> Vec<PathBuf> {
        file.manual_mock_specifiers
            .iter()
            .flat_map(|(specifier, kind)| resolve(specifier, *kind))
            .flat_map(|target| adjacent_mock_paths(&target))
            .filter(|path| {
                // Plans retain non-skipped deletions as resource targets only.
                self.contains_visible(path) || self.resource_candidates()
                    .binary_search_by(|candidate| {
                        crate::codebase::ts_source::cmp_os_str_paths(candidate, path)
                    })
                    .is_ok()
            })
            .collect()
    }
}

fn adjacent_mock_paths(target: &Path) -> Vec<PathBuf> {
    let Some((dir, name)) = target.parent().zip(target.file_name()) else {
        return Vec::new();
    };
    let exact = dir.join("__mocks__").join(name);
    let is_ts_js = target
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| crate::codebase::ts_source::TS_JS_EXTENSIONS.contains(&ext));
    if !is_ts_js {
        return vec![exact];
    }
    let mut paths = Vec::with_capacity(crate::codebase::ts_source::TS_JS_EXTENSIONS.len());
    paths.push(exact);
    for extension in crate::codebase::ts_source::TS_JS_EXTENSIONS {
        let candidate = paths[0].with_extension(extension);
        if candidate != paths[0] {
            paths.push(candidate);
        }
    }
    paths
}

fn collect_manual_mocks(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &WorkspaceFallbackResolver<'_>,
    pass: &mut TestEdgePass,
) {
    let files = inputs.graph_files;
    let interner = &inputs.interner;
    // An alias may resolve only when the owning Jest project is known.
    // Keep its specifier even when ordinary resolution produced no edges.
    let mocks: Vec<_> = files.indexable().par_iter().filter_map(|path| {
        let file = facts.get_ts_facts(path)?;
        if file.manual_mock_specifiers.is_empty() {
            return None;
        }
        let targets = files.manual_mock_targets(file, |specifier, kind| resolver.resolve_for_load(specifier, path, kind));
        let calls: Vec<_> = file.manual_mock_specifiers.iter()
            .map(|(name, kind)| (name.clone(), resolver.emitted_load(path, *kind)))
            .collect();
        Some((path, calls, targets))
    }).collect();
    for (path, specifiers, targets) in mocks {
        pass.manual_mocks.push((path.clone(), specifiers));
        for mock in targets {
            pass.edges.push((
                NodeId::file_in(interner, path),
                NodeId::file_in(interner, &mock),
                EdgeKind::Resource,
            ));
        }
    }
}

impl VitestSetupProject {
    fn mapped_manual_mocks<'a>(
        &'a self,
        specifier: &'a str,
        load: ImportKind,
        known: &'a crate::fx::PathSet,
    ) -> impl Iterator<Item = PathBuf> + 'a {
        self.module_name_mapper.iter().filter_map(move |mapper| {
            mapper.resolve_visible(specifier, std::iter::once(load), |path| known.contains(path))
        })
        .flat_map(|target| adjacent_mock_paths(&target))
        .filter(move |path| known.contains(path))
    }
}
