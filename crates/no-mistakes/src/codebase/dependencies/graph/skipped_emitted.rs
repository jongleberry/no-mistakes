#[derive(Clone, Default)]
struct EmittedOutputsState {
    computed: bool,
    pairs: std::sync::Arc<Vec<(PathBuf, PathBuf)>>,
    outputs: std::sync::Arc<Vec<PathBuf>>,
    unparsed_outputs: std::sync::Arc<Vec<PathBuf>>,
}

impl EmittedOutputsState {
    fn is_empty(&self) -> bool {
        self.outputs.is_empty() && self.pairs.is_empty()
    }
}

fn contains_sorted_path(paths: &[PathBuf], target: &Path) -> bool {
    paths
        .binary_search_by(|candidate| crate::codebase::ts_source::cmp_os_str_paths(candidate, target))
        .is_ok()
}

impl GraphFiles {
    /// Register emitted JS output paths for sources whose owning tsconfig
    /// declares both `rootDir` and `outDir`. Outputs under configured
    /// `skipDirectories` are dropped. Only outputs with no real file in the
    /// visible inventory are marked virtual.
    pub(crate) fn set_emitted_outputs(
        &mut self,
        catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
    ) {
        if !catalog.has_emit_layouts() {
            return;
        }
        let (skip_directories, follow_build_output, visible_paths) = match &self.skipped.source {
            SkippedCandidateSource::Empty => (&[][..], false, None),
            SkippedCandidateSource::Deferred {
                visible_paths,
                skip_directories,
                follow_build_output,
            } => (
                skip_directories.as_ref(),
                *follow_build_output,
                Some(visible_paths.as_ref()),
            ),
        };
        let root = &self.skipped.root;
        let pairs: Vec<(PathBuf, PathBuf)> = catalog
            .emitted_outputs(self.indexable())
            .into_iter()
            .filter(|(_, out)| {
                skip_directories.is_empty()
                    || !crate::codebase::ts_source::is_under_configured_skip_directories(
                        root,
                        out,
                        skip_directories,
                    )
            })
            .collect();
        let tracked: Option<crate::fx::PathSet> = visible_paths.map(|paths| {
            paths
                .iter()
                .map(|p| crate::codebase::ts_resolver::normalize_path(p))
                .collect()
        });
        let mut outputs = Vec::new();
        let mut unparsed_outputs = Vec::new();
        for (_, out) in &pairs {
            if self.ordinary().contains_visible(out) {
                continue;
            }
            outputs.push(out.clone());
        }
        crate::codebase::ts_source::sort_os_str_paths(&mut outputs);
        outputs.dedup();
        for out in &outputs {
            let is_tracked = tracked.as_ref().is_some_and(|set| set.contains(out));
            let is_virtual = !is_tracked;
            let is_withheld_build = is_tracked
                && !follow_build_output
                && crate::codebase::ts_source::build_output_source(root, out);
            if is_virtual || is_withheld_build {
                unparsed_outputs.push(out.clone());
            }
        }
        let next = EmittedOutputsState {
            computed: true,
            pairs: std::sync::Arc::new(pairs),
            outputs: std::sync::Arc::new(outputs),
            unparsed_outputs: std::sync::Arc::new(unparsed_outputs),
        };
        if next.is_empty() && self.skipped.emitted.is_empty() {
            self.skipped.emitted = next;
            return;
        }
        self.skipped.emitted = next;
        self.forget_skipped_resolution();
    }

    pub(crate) fn precomputed_emitted_pairs(&self) -> Option<&[(PathBuf, PathBuf)]> {
        self.skipped
            .emitted
            .computed
            .then_some(self.skipped.emitted.pairs.as_slice())
    }

    pub(crate) fn emitted_pairs(&self) -> &[(PathBuf, PathBuf)] {
        &self.skipped.emitted.pairs
    }

    pub(crate) fn emitted_outputs(&self) -> &[PathBuf] {
        &self.skipped.emitted.outputs
    }

    pub(crate) fn unparsed_emitted_outputs(&self) -> &[PathBuf] {
        &self.skipped.emitted.unparsed_outputs
    }

    pub(crate) fn is_emitted_output(&self, path: &Path) -> bool {
        contains_sorted_path(&self.skipped.emitted.outputs, path)
    }

    pub(crate) fn is_unparsed_emitted_output(&self, path: &Path) -> bool {
        contains_sorted_path(&self.skipped.emitted.unparsed_outputs, path)
    }
}
