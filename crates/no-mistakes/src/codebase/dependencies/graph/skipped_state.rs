/// Source files in built-in skipped folders that a universe may admit when an
/// analyzed file imports them.
#[derive(Default)]
struct SkippedFiles {
    root: PathBuf,
    candidates: std::sync::Arc<Vec<PathBuf>>,
    /// Bitmask over [`ADMITTABLE_SKIP_DIRS`] present in `candidates`.
    candidate_dir_mask: u8,
    tiers: std::sync::OnceLock<std::sync::Arc<SkippedTiers>>,
    /// Imports of this universe resolve in two steps.
    tiered: bool,
    /// Every import of this universe was tried and none admits a candidate.
    probed: bool,
}

/// The two resolution views. An import resolves against `ordinary` first and
/// only one without a target is tried against `reachable`, so no existing link
/// moves. `reachable` has its own cache because resolver keys do not name the
/// visible files.
pub(crate) struct SkippedTiers {
    ordinary: GraphFiles,
    reachable: GraphFiles,
    cache: crate::codebase::ts_resolver::ImportResolutionCache,
}

impl GraphFiles {
    pub(crate) fn set_skipped_candidates(&mut self, root: &Path, candidates: Vec<PathBuf>) {
        let root = crate::codebase::ts_resolver::normalize_path(root);
        let candidate_dir_mask = compute_candidate_dir_mask(&root, &candidates);
        self.skipped = SkippedFiles {
            root,
            candidates: std::sync::Arc::new(candidates),
            candidate_dir_mask,
            ..SkippedFiles::default()
        };
    }

    pub(crate) fn skipped_root(&self) -> &Path {
        &self.skipped.root
    }

    pub(crate) fn skipped_candidates(&self) -> &[PathBuf] {
        &self.skipped.candidates
    }

    pub(crate) fn has_skipped_candidates(&self) -> bool {
        !self.skipped.candidates.is_empty()
    }

    pub(crate) fn candidate_dir_mask(&self) -> u8 {
        self.skipped.candidate_dir_mask
    }

    /// The universe changed, so what was resolved over it no longer holds.
    fn forget_skipped_resolution(&mut self) {
        self.skipped.tiers.take();
        self.skipped.probed = false;
    }

    /// This universe without the admitted files.
    pub fn ordinary(&self) -> &GraphFiles {
        match self.active_tiers() {
            Some(tiers) => &tiers.ordinary,
            None => self,
        }
    }

    fn active_tiers(&self) -> Option<&SkippedTiers> {
        let tiers = self.skipped.tiers.get().filter(|_| self.skipped.tiered);
        tiers.map(AsRef::as_ref)
    }

    fn initialized_tiers(&self) -> Option<&SkippedTiers> {
        self.skipped.tiers.get().map(AsRef::as_ref)
    }

    fn reachable_visible_path(&self, target: &Path) -> Option<&Path> {
        self.initialized_tiers()
            .and_then(|tiers| tiers.reachable.visible_path(target))
    }

    fn get_or_init_tiers(
        &self,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> &SkippedTiers {
        self.skipped
            .tiers
            .get_or_init(|| {
                session.record_work("graph.skipped_tier_builds", 1);
                std::sync::Arc::new(SkippedTiers {
                    ordinary: self.unadmitted_copy(),
                    reachable: self.with_files(&self.skipped.candidates),
                    cache: Default::default(),
                })
            })
            .as_ref()
    }

    fn tiers(&self) -> std::sync::Arc<SkippedTiers> {
        std::sync::Arc::clone(self.skipped.tiers.get_or_init(|| {
            std::sync::Arc::new(SkippedTiers {
                ordinary: self.unadmitted_copy(),
                reachable: self.with_files(&self.skipped.candidates),
                cache: Default::default(),
            })
        }))
    }

    fn mark_tiered(
        &mut self,
        candidates: std::sync::Arc<Vec<PathBuf>>,
        tiers: std::sync::Arc<SkippedTiers>,
    ) {
        let candidate_dir_mask = self.skipped.candidate_dir_mask;
        self.skipped = SkippedFiles {
            root: self.skipped.root.clone(),
            candidates,
            candidate_dir_mask,
            tiers: std::sync::OnceLock::from(tiers),
            tiered: true,
            probed: false,
        };
    }

    /// The same files under the same universe identity, with no admitted state.
    fn unadmitted_copy(&self) -> GraphFiles {
        let mut canonical_visible = CanonicalVisible::empty();
        canonical_visible.share_universe(self.canonical_visible.universe());
        GraphFiles {
            all: std::sync::Arc::clone(&self.all),
            indexable: std::sync::Arc::clone(&self.indexable),
            visible: self.visible.clone(),
            canonical_visible,
            scoped_visible: std::sync::OnceLock::new(),
            resource_candidates: std::sync::Arc::clone(&self.resource_candidates),
            skipped: SkippedFiles {
                root: self.skipped.root.clone(),
                candidates: std::sync::Arc::clone(&self.skipped.candidates),
                candidate_dir_mask: self.skipped.candidate_dir_mask,
                ..SkippedFiles::default()
            },
        }
    }

    /// A new universe that also holds `files` as visible source.
    fn with_files(&self, files: &[PathBuf]) -> GraphFiles {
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
        indexable.extend(files.iter().filter(|path| is_indexable(path)).cloned());
        crate::codebase::ts_source::sort_os_str_paths(&mut indexable);
        indexable.dedup();
        let mut universe = self.unadmitted_copy();
        universe.all = std::sync::Arc::new(all);
        universe.visible = visible;
        universe.indexable = std::sync::Arc::new(indexable);
        universe.canonical_visible.bump_universe();
        universe
    }
}
