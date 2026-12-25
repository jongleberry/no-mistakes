#[derive(Clone, Default)]
enum SkippedCandidateSource {
    #[default]
    Empty,
    Deferred {
        visible_paths: std::sync::Arc<Vec<PathBuf>>,
        skip_directories: std::sync::Arc<[String]>,
    },
}

/// Source files in built-in skipped folders that a universe may admit when an
/// analyzed file imports them.
#[derive(Default)]
struct SkippedFiles {
    root: PathBuf,
    source: SkippedCandidateSource,
    /// Bitmask over [`ADMITTABLE_SKIP_DIRS`] present in `source`.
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
    pub(crate) fn set_deferred_skipped_candidates(
        &mut self,
        root: &Path,
        visible_paths: std::sync::Arc<Vec<PathBuf>>,
        skip_directories: Vec<String>,
    ) {
        let root = crate::codebase::ts_resolver::normalize_path(root);
        let candidate_dir_mask = crate::codebase::ts_source::skipped_import_candidate_dir_mask(
            &root,
            &skip_directories,
            &visible_paths,
        );
        self.skipped = if candidate_dir_mask == 0 {
            SkippedFiles::default()
        } else {
            SkippedFiles {
                root,
                source: SkippedCandidateSource::Deferred {
                    visible_paths,
                    skip_directories: skip_directories.into(),
                },
                candidate_dir_mask,
                ..SkippedFiles::default()
            }
        };
    }

    pub(crate) fn apply_skip_directories(&mut self, skip_directories: &[String]) {
        let SkippedCandidateSource::Deferred {
            visible_paths,
            skip_directories: current,
        } = &mut self.skipped.source
        else {
            return;
        };
        if current.as_ref() == skip_directories {
            return;
        }
        let mask = crate::codebase::ts_source::skipped_import_candidate_dir_mask(
            &self.skipped.root,
            skip_directories,
            visible_paths,
        );
        if mask == 0 {
            self.skipped = SkippedFiles::default();
        } else {
            *current = skip_directories.into();
            self.skipped.candidate_dir_mask = mask;
            self.skipped.tiers.take();
            self.skipped.probed = false;
        }
    }

    pub(crate) fn skipped_root(&self) -> &Path {
        &self.skipped.root
    }

    pub(crate) fn has_skipped_candidates(&self) -> bool {
        self.skipped.candidate_dir_mask != 0
    }

    pub(crate) fn is_skipped_tiered_or_probed(&self) -> bool {
        self.skipped.tiered || self.skipped.probed
    }

    pub(crate) fn mark_skipped_probed(&mut self) {
        self.skipped.probed = true;
    }

    pub(crate) fn candidate_dir_mask(&self) -> u8 {
        self.skipped.candidate_dir_mask
    }

    fn materialize_skipped_candidates(&self) -> Vec<PathBuf> {
        match &self.skipped.source {
            SkippedCandidateSource::Empty => Vec::new(),
            SkippedCandidateSource::Deferred {
                visible_paths,
                skip_directories,
            } => crate::codebase::ts_source::discover_skipped_import_candidates(
                &self.skipped.root,
                skip_directories,
                visible_paths,
            ),
        }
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
    ) -> &std::sync::Arc<SkippedTiers> {
        self.skipped.tiers.get_or_init(|| {
            session.record_work("graph.skipped_tier_builds", 1);
            let candidates = self.materialize_skipped_candidates();
            std::sync::Arc::new(SkippedTiers {
                ordinary: self.unadmitted_copy(),
                reachable: self.with_files(&candidates),
                cache: Default::default(),
            })
        })
    }

    fn mark_tiered(
        &mut self,
        source: SkippedCandidateSource,
        tiers: std::sync::Arc<SkippedTiers>,
    ) {
        let candidate_dir_mask = self.skipped.candidate_dir_mask;
        self.skipped = SkippedFiles {
            root: self.skipped.root.clone(),
            source,
            candidate_dir_mask,
            tiers: std::sync::OnceLock::from(tiers),
            tiered: true,
            probed: false,
        };
    }

}

include!("skipped_state_universe.rs");
