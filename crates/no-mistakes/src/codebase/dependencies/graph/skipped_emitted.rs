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
    pub(crate) fn emitted_source_candidates(&self) -> std::borrow::Cow<'_, [PathBuf]> {
        let SkippedCandidateSource::Deferred {
            visible_paths,
            skip_directories,
            ..
        } = &self.skipped.source
        else {
            return std::borrow::Cow::Borrowed(self.indexable());
        };
        let root = self.skipped.root.as_path();
        let has_skipped_sources = self.skipped.candidate_dir_mask != 0
            || self.skipped.withheld_build_output_mask != 0
            || self.skipped.fixtures_outside_build_output;
        let skipped = if has_skipped_sources {
            crate::codebase::ts_source::discover_skipped_import_candidates(
                root,
                skip_directories,
                true,
                visible_paths,
            )
        } else {
            Vec::new()
        };
        if skipped.is_empty() && skip_directories.is_empty() {
            return std::borrow::Cow::Borrowed(self.indexable());
        }
        let skip_matcher = crate::codebase::ts_source::SkipDirMatcher::from_slice(skip_directories);
        let mut sources: Vec<PathBuf> = self
            .indexable()
            .iter()
            .filter(|path| {
                skip_directories.is_empty() || !skip_matcher.matches(root, path, false)
            })
            .cloned()
            .collect();
        sources.extend(skipped);
        crate::codebase::ts_source::sort_os_str_paths(&mut sources);
        sources.dedup();
        std::borrow::Cow::Owned(sources)
    }

    /// Register emitted JS output paths for sources whose owning tsconfig
    /// declares both `rootDir` and `outDir`. Outputs under configured
    /// `skipDirectories` are dropped. Only outputs with no real file in the
    /// visible inventory are marked virtual.
    #[doc(hidden)]
    pub fn set_emitted_outputs(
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
        let source_candidates = self.emitted_source_candidates();
        let pairs: Vec<(PathBuf, PathBuf)> = catalog
            .emitted_outputs(source_candidates.as_ref())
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

    #[doc(hidden)]
    pub fn emitted_pairs(&self) -> &[(PathBuf, PathBuf)] {
        &self.skipped.emitted.pairs
    }

    pub(crate) fn emitted_outputs(&self) -> &[PathBuf] {
        &self.skipped.emitted.outputs
    }

    #[doc(hidden)]
    pub fn unparsed_emitted_outputs(&self) -> &[PathBuf] {
        &self.skipped.emitted.unparsed_outputs
    }

    pub(crate) fn is_emitted_output(&self, path: &Path) -> bool {
        contains_sorted_path(&self.skipped.emitted.outputs, path)
    }

    #[doc(hidden)]
    pub fn is_unparsed_emitted_output(&self, path: &Path) -> bool {
        contains_sorted_path(&self.skipped.emitted.unparsed_outputs, path)
    }
}
