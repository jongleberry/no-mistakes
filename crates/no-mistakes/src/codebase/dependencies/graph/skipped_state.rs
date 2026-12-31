#[derive(Clone, Default)]
enum SkippedCandidateSource {
    #[default]
    Empty,
    Deferred {
        visible_paths: std::sync::Arc<Vec<PathBuf>>,
        skip_directories: std::sync::Arc<[String]>,
        follow_build_output: bool,
    },
}

type RunnerCandidates =
    dashmap::DashMap<std::ffi::OsString, std::sync::Arc<std::sync::OnceLock<bool>>>;

/// Source files in built-in skipped folders, and emitted outputs (including
/// unbuilt/virtual ones outside skipped folders), that a universe may admit
/// when an analyzed file imports them.
#[derive(Default)]
struct SkippedFiles {
    root: PathBuf,
    source: SkippedCandidateSource,
    /// Bitmask over [`ADMITTABLE_SKIP_DIRS`] present in `source`.
    candidate_dir_mask: u8,
    /// Bitmask over [`BUILD_OUTPUT_DIR_MASK`] withheld while
    /// `filesystem.followBuildOutput` is `false`.
    withheld_build_output_mask: u8,
    /// True when at least one non-excluded `fixtures` file lies outside
    /// `build`, `coverage`, `dist`, and `target`.
    fixtures_outside_build_output: bool,
    emitted: EmittedOutputsState,
    tiers: std::sync::OnceLock<std::sync::Arc<SkippedTiers>>,
    runner_candidates: std::sync::OnceLock<RunnerCandidates>,
    /// Importers retained by the combined fixture and build-output filter.
    build_importers: Option<Vec<PathBuf>>,
    /// Cached repo-wide count of omitted build-output imports for dependents.
    omitted_build_output_count: std::sync::OnceLock<usize>,
    /// Imports of this universe resolve in two steps.
    tiered: bool,
    /// Every import of this universe was tried and none admits a candidate.
    probed: bool,
}

/// The two resolution views. An import resolves against `ordinary` first and
/// only one without a target is tried against `ordinary ∪ candidates`, so no
/// existing link moves and ordinary paths are neither cloned nor re-normalized.
/// The skipped tier keeps its own cache because resolver keys do not name the
/// visible files.
pub(crate) struct SkippedTiers {
    ordinary: GraphFiles,
    candidates: GraphFiles,
    reachable_visible:
        std::sync::OnceLock<std::sync::Arc<dyn crate::codebase::ts_resolver::VisiblePathLookup>>,
    cache: crate::codebase::ts_resolver::ImportResolutionCache,
}

impl SkippedTiers {
    pub(crate) fn reachable_visible(
        &self,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> &std::sync::Arc<dyn crate::codebase::ts_resolver::VisiblePathLookup> {
        self.reachable_visible.get_or_init(|| {
            let base = session.normalized_visible(&self.ordinary);
            let extra = session.normalized_visible(&self.candidates);
            // Reuse both frozen memberships for reverse canonical lookups.
            // A skipped target need not trigger a scan of every ordinary file.
            let _ = self.ordinary.scoped_visible.set(base.paths_arc().clone());
            let _ = self.candidates.scoped_visible.set(extra.paths_arc().clone());
            std::sync::Arc::new(UnionVisible::new(base, extra))
        })
    }

    pub(crate) fn contains_reachable(&self, path: &Path) -> bool {
        self.ordinary.contains_visible(path) || self.candidates.contains_visible(path)
    }
}

impl GraphFiles {
    #[doc(hidden)]
    pub fn set_deferred_skipped_candidates(
        &mut self,
        root: &Path,
        visible_paths: std::sync::Arc<Vec<PathBuf>>,
        skip_directories: Vec<String>,
        follow_build_output: bool,
    ) {
        let root = crate::codebase::ts_resolver::normalize_path(root);
        let masks = crate::codebase::ts_source::skipped_import_candidate_dir_masks(
            &root,
            &skip_directories,
            follow_build_output,
            &visible_paths,
        );
        self.skipped = SkippedFiles {
            root,
            source: SkippedCandidateSource::Deferred {
                visible_paths,
                skip_directories: skip_directories.into(),
                follow_build_output,
            },
            candidate_dir_mask: masks.admittable,
            withheld_build_output_mask: masks.withheld_build_output,
            fixtures_outside_build_output: masks.fixtures_outside_build_output,
            ..SkippedFiles::default()
        };
    }

    pub(crate) fn candidate_dir_mask(&self) -> u8 {
        self.skipped.candidate_dir_mask
    }

    fn materialize_skipped_candidates(
        &self,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Vec<PathBuf> {
        session.record_work("graph.skipped_candidate_scans", 1);
        let mut candidates = match &self.skipped.source {
            SkippedCandidateSource::Empty => Vec::new(),
            SkippedCandidateSource::Deferred { visible_paths, skip_directories, follow_build_output } => {
                crate::codebase::ts_source::discover_skipped_import_candidates(
                    &self.skipped.root, skip_directories, *follow_build_output, visible_paths,
                )
            }
        };
        candidates.extend(self.skipped.emitted.outputs.iter().cloned());
        candidates
    }

    /// The universe changed, so what was resolved over it no longer holds.
    fn forget_skipped_resolution(&mut self) {
        self.skipped.tiers.take();
        self.skipped.runner_candidates.take();
        self.skipped.build_importers = None;
        self.skipped.omitted_build_output_count = std::sync::OnceLock::new();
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
        self.initialized_tiers().and_then(|tiers| {
            tiers
                .ordinary
                .visible_path(target)
                .or_else(|| tiers.candidates.visible_path(target))
        })
    }

    fn get_or_init_tiers(
        &self,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> &std::sync::Arc<SkippedTiers> {
        self.skipped.tiers.get_or_init(|| {
            session.record_work("graph.skipped_tier_builds", 1);
            let candidates = self.materialize_skipped_candidates(session);
            std::sync::Arc::new(SkippedTiers {
                ordinary: self.unadmitted_copy(),
                candidates: GraphFiles::from_visible_candidates(candidates),
                reachable_visible: std::sync::OnceLock::new(),
                cache: Default::default(),
            })
        })
    }

    fn mark_tiered(&mut self, source: SkippedCandidateSource, tiers: std::sync::Arc<SkippedTiers>) {
        let candidate_dir_mask = self.skipped.candidate_dir_mask;
        let withheld_build_output_mask = self.skipped.withheld_build_output_mask;
        let fixtures_outside_build_output = self.skipped.fixtures_outside_build_output;
        let emitted = self.skipped.emitted.clone();
        self.skipped = SkippedFiles {
            root: self.skipped.root.clone(), source, candidate_dir_mask, withheld_build_output_mask,
            fixtures_outside_build_output, emitted, tiers: std::sync::OnceLock::from(tiers),
            omitted_build_output_count: std::sync::OnceLock::new(), build_importers: None,
            runner_candidates: Default::default(),
            tiered: true, probed: false,
        };
    }
}

include!("skipped_emitted.rs");
include!("skipped_state_config.rs");
include!("skipped_state_universe.rs");
