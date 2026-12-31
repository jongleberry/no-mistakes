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
        // Include candidates before the closure has loaded the forwarding modules.
        // Only verified runner bindings can contribute edges in collect_manual_mocks.
        self.adjacent_targets(file.manual_mock_specifiers.iter(), resolve)
    }

    fn adjacent_targets<'a, T: IntoIterator<Item = PathBuf>>(
        &self,
        calls: impl Iterator<Item = &'a no_mistakes_ts_facts::module_facts::ManualMock>,
        resolve: impl Fn(&str, ImportKind) -> T,
    ) -> Vec<PathBuf> {
        calls.flat_map(|call| call.paths.iter().flat_map(|name| resolve(name, call.kind)))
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
        use manual_binding::Runner;
        let mut proven = Vec::new();
        let mut lines = Vec::new();
        for call in &file.manual_mock_specifiers {
            let runner = call.binding.as_ref().map(|binding| manual_binding::runner(path, binding, resolver, facts));
            if matches!(runner, Some(Runner::Unrelated)) {
                continue;
            }
            let uncertain_runner = call.wrapped || matches!(runner, Some(Runner::Uncertain));
            if !uncertain_runner {
                proven.push(call);
            }
            if uncertain_runner || call.unknown {
                let targets = if call.unknown { None } else {
                    call.paths.iter().map(|name| resolver.resolve_for_load(name, path, call.kind)).collect()
                };
                lines.push(ManualWarning { line: call.line, targets, uncertain_runner });
            }
        }
        let targets = files.adjacent_targets(proven.iter().copied(), |specifier, kind| resolver.resolve_for_load(specifier, path, kind));
        let calls: Vec<_> = proven.iter().flat_map(|call| call.paths.iter().map(|name| (name.clone(), resolver.emitted_load(path, call.kind))))
            .collect();
        Some((path, calls, targets, lines))
    }).collect();
    for (path, specifiers, targets, lines) in mocks {
        pass.manual_mocks.push((path.clone(), specifiers, lines));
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

impl DepGraph {
    pub(crate) fn unknown_manual_mocks(&self, changed: &[PathBuf]) -> Vec<(&Path, u32, bool)> {
        let mut calls = Vec::new();
        let relevant = std::cell::OnceCell::new();
        for (file, targets) in &self.import_targets {
            for warning in targets.extras().into_iter().flat_map(|extras| &extras.unknown_mock_lines) {
                let mocks = relevant.get_or_init(|| {
                    let adjacent: FxHashSet<_> = changed.iter().flat_map(|path| adjacent_mock_paths(path)).collect();
                    let mut mocks: FxHashSet<_> = changed.iter().filter(|path| {
                        path.parent().and_then(Path::file_name).is_some_and(|name| name == "__mocks__")
                    }).collect();
                    mocks.extend(self.visible_files.iter().filter(|path| adjacent.contains(*path)));
                    mocks
                });
                if mocks.is_empty() {
                    return calls;
                }
                if warning.targets.as_ref().is_none_or(|paths| paths.iter().any(|path| {
                    adjacent_mock_paths(path).iter().any(|mock| mocks.contains(mock))
                })) {
                    calls.push((file.as_ref(), warning.line, warning.uncertain_runner));
                }
            }
        }
        calls
    }
}
