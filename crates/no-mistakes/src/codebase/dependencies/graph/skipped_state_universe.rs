impl GraphFiles {
    /// Keep the project closure narrow, but preserve ordinary-first resolution
    /// when its imports admitted files from the discovery fallback tier.
    #[doc(hidden)]
    pub fn project_skipped_imports(
        &mut self,
        discovery: &GraphFiles,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) {
        if discovery.initialized_tiers().is_none() {
            // A runner can seed output tests without any import missing its
            // ordinary target. Keep those tests in the fallback tier too.
            if !discovery.has_skipped_candidates()
                || !self.iter_visible().any(|path| {
                    !discovery.contains_visible(path)
                        && (discovery.is_emitted_output(path)
                            || crate::codebase::ts_source::build_output_source(
                                discovery.skipped_root(),
                                path,
                            ))
                })
            {
                return;
            }
            discovery.get_or_init_tiers(session);
        }
        let mut ordinary = self.unadmitted_copy();
        let mut admitted = Vec::new();
        for (path, visible) in ordinary.all.iter().zip(&mut ordinary.visible) {
            if *visible == 1
                && !discovery.contains_visible(path)
                && discovery.reachable_visible_path(path).is_some()
            {
                *visible = 0;
                admitted.push(path.clone());
            }
        }
        if admitted.is_empty() {
            return;
        }
        ordinary.canonical_visible.bump_universe();
        // Another ordinary link may still own the same real path.
        ordinary.scoped_visible.take();
        self.skipped.root = discovery.skipped.root.clone();
        self.skipped.candidate_dir_mask = discovery.candidate_dir_mask();
        self.skipped.emitted = discovery.skipped.emitted.clone();
        let tiers = std::sync::Arc::new(SkippedTiers {
            ordinary,
            candidates: GraphFiles::from_visible_candidates(admitted),
            reachable_visible: std::sync::OnceLock::new(),
            cache: Default::default(),
        });
        self.mark_tiered(discovery.skipped.source.clone(), tiers);
    }

    /// The same files under the same universe identity, with no admitted state.
    fn unadmitted_copy(&self) -> GraphFiles {
        let mut canonical_visible = CanonicalVisible::empty();
        canonical_visible.share_universe(self.canonical_visible.universe());
        let scoped_visible = std::sync::OnceLock::new();
        if let Some(prepared) = self.scoped_visible.get() {
            let _ = scoped_visible.set(std::sync::Arc::clone(prepared));
        }
        GraphFiles {
            all: std::sync::Arc::clone(&self.all),
            indexable: std::sync::Arc::clone(&self.indexable),
            visible: self.visible.clone(),
            linked_inputs: self.linked_inputs.clone(),
            query_imports: self.query_imports.clone(),
            canonical_visible,
            role_configs: self.role_configs.clone(),
            scoped_visible,
            resource_candidates: std::sync::Arc::clone(&self.resource_candidates),
            skipped: SkippedFiles {
                root: self.skipped.root.clone(),
                source: self.skipped.source.clone(),
                candidate_dir_mask: self.skipped.candidate_dir_mask,
                withheld_build_output_mask: self.skipped.withheld_build_output_mask,
                fixtures_outside_build_output: self.skipped.fixtures_outside_build_output,
                emitted: self.skipped.emitted.clone(),
                ..SkippedFiles::default()
            },
        }
    }

    /// Resolution-only universe holding just the skipped candidate paths.
    fn from_visible_candidates(mut files: Vec<PathBuf>) -> GraphFiles {
        crate::codebase::ts_source::sort_os_str_paths(&mut files);
        files.dedup();
        let visible = vec![1u8; files.len()];
        GraphFiles {
            all: std::sync::Arc::new(files),
            indexable: std::sync::Arc::new(Vec::new()),
            visible,
            linked_inputs: None,
            query_imports: None,
            canonical_visible: CanonicalVisible::empty(),
            role_configs: None,
            scoped_visible: std::sync::OnceLock::new(),
            resource_candidates: std::sync::Arc::new(Vec::new()),
            skipped: SkippedFiles::default(),
        }
    }

    /// A new universe that also holds `files` as visible source.
    fn with_admitted_files(&self, files: &[PathBuf], skip_indexable: impl Fn(&Path) -> bool) -> GraphFiles {
        let mut entries: Vec<(PathBuf, u8)> = self
            .all
            .iter()
            .cloned()
            .zip(self.visible.iter().copied())
            .chain(files.iter().cloned().map(|path| (path, 1)))
            .collect();
        entries
            .sort_by(|left, right| crate::codebase::ts_source::cmp_os_str_paths(&left.0, &right.0));
        entries.dedup_by(|later, first| {
            let same = first.0 == later.0;
            if same {
                first.1 = first.1.max(later.1);
            }
            same
        });
        let (all, visible): (Vec<_>, Vec<_>) = entries.into_iter().unzip();
        let mut indexable = self.indexable.as_ref().clone();
        indexable.extend(
            files
                .iter()
                .filter(|path| is_indexable(path) && !skip_indexable(path))
                .cloned(),
        );
        crate::codebase::ts_source::sort_os_str_paths(&mut indexable);
        indexable.dedup();
        let mut universe = self.unadmitted_copy();
        universe.all = std::sync::Arc::new(all);
        universe.visible = visible;
        universe.indexable = std::sync::Arc::new(indexable);
        universe.canonical_visible.bump_universe();
        if let Some(prepared) = universe.scoped_visible.get_mut() {
            // Preserve the ordinary tier and normalize only newly admitted files.
            std::sync::Arc::make_mut(prepared).extend(
                crate::codebase::ts_resolver::normalized_visible_path_set(files.iter().cloned()),
            );
        }
        universe
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "skipped_state_universe_tests.rs"]
mod linked_admission;
