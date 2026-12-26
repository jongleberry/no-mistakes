use super::{
    for_each_import_operation, module_references, path_has_admittable_dir, vitest_import_calls,
    GraphFiles, GraphImportResolver, ImportKind, ImportResolution, SkippedConfigRule,
    SkippedPreFilter, TsConfig, TsFactLookup, TsFactMap, TsFileFacts,
};
use anyhow::Result;
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// What the admission step borrows from the request to resolve imports.
pub(crate) struct SkippedImportProbe<'a> {
    pub(crate) tsconfig: &'a TsConfig,
    pub(crate) tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    pub(crate) workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    pub(crate) import_resolution_cache:
        Option<&'a crate::codebase::ts_resolver::ImportResolutionCache>,
    pub(crate) session: &'a crate::codebase::analysis_session::AnalysisSession,
}

impl GraphFiles {
    pub(crate) fn is_skipped_tiered_or_probed(&self) -> bool {
        self.skipped.tiered || self.skipped.probed
    }

    pub(crate) fn mark_skipped_probed(&mut self) {
        self.skipped.probed = true;
    }

    pub(crate) fn build_output_importers(&self) -> &[PathBuf] {
        self.skipped.build_importers.as_deref().unwrap_or(self.indexable())
    }

    /// Collect the indexable files that have at least one non-computed import
    /// which may target a built-in skipped folder. Scans import texts once
    /// without building a resolver or allocating a skipped candidate list.
    pub(crate) fn collect_skipped_import_candidate_files(
        &self,
        probe: &SkippedImportProbe<'_>,
        facts: &dyn TsFactLookup,
    ) -> Vec<PathBuf> {
        if self.is_skipped_tiered_or_probed() || !self.has_skipped_candidates() {
            return Vec::new();
        }
        let prefilter = SkippedPreFilter::new(
            self.skipped_root(),
            self.candidate_dir_mask() | self.withheld_build_output_mask(),
            probe.tsconfig,
            probe.tsconfig_catalog,
            probe.session,
        );
        probe
            .session
            .record_work("graph.skipped_import_probes", self.indexable.len() as u64);
        let matches = |path: &PathBuf| {
            let Some(file) = facts.get_ts_facts(path) else {
                // A lazy importer may acquire facts before diagnostics run.
                return self.withheld_build_output_mask() != 0;
            };
            let in_skipped_dir = path_has_admittable_dir(prefilter.root, path, prefilter.dir_mask);
            file_has_candidate_specifier(file, path, in_skipped_dir, &prefilter, probe.workspace)
        };
        if self.indexable.len() >= 1024 {
            self.indexable
                .par_iter()
                .filter(|path| matches(path))
                .cloned()
                .collect()
        } else {
            self.indexable
                .iter()
                .filter(|path| matches(path))
                .cloned()
                .collect()
        }
    }

    /// Admit the files in built-in skipped folders that analyzed files import,
    /// and then the ones those import, until nothing is added. `facts` must
    /// cover this universe; `collect` parses each admitted file once.
    pub(crate) fn admit_skipped_imports(
        &mut self,
        probe: SkippedImportProbe<'_>,
        facts: &dyn TsFactLookup,
        collect: impl Fn(&[PathBuf]) -> TsFactMap,
    ) -> Result<Option<TsFactMap>> {
        if self.is_skipped_tiered_or_probed() || !self.has_skipped_candidates() {
            return Ok(None);
        }
        let initial_frontier = self.collect_skipped_import_candidate_files(&probe, facts);
        // Keep the union only for the unchanged universe. Admission can add
        // importers, in which case diagnostics use the expanded index.
        let build_importers = (self.withheld_build_output_mask() != 0)
            .then(|| initial_frontier.clone());
        let admitted =
            self.admit_skipped_imports_from_candidates(initial_frontier, probe, facts, collect)?;
        if admitted.is_none() {
            self.skipped.build_importers = build_importers;
        }
        Ok(admitted)
    }

    /// Same as [`Self::admit_skipped_imports`], reusing the candidate files
    /// returned by [`Self::collect_skipped_import_candidate_files`].
    pub(crate) fn admit_skipped_imports_from_candidates(
        &mut self,
        initial_frontier: Vec<PathBuf>,
        probe: SkippedImportProbe<'_>,
        facts: &dyn TsFactLookup,
        collect: impl Fn(&[PathBuf]) -> TsFactMap,
    ) -> Result<Option<TsFactMap>> {
        if self.is_skipped_tiered_or_probed() || !self.has_skipped_candidates() {
            return Ok(None);
        }
        if initial_frontier.is_empty() {
            self.mark_skipped_probed();
            return Ok(None);
        }
        let prefilter = SkippedPreFilter::new(
            self.skipped_root(),
            self.candidate_dir_mask(),
            probe.tsconfig,
            probe.tsconfig_catalog,
            probe.session,
        );
        let resolver = GraphImportResolver::new_lazy(
            probe.tsconfig,
            probe.tsconfig_catalog,
            self,
            None,
            probe.import_resolution_cache,
            probe.session,
        );
        let mut admitted: BTreeSet<PathBuf> = BTreeSet::new();
        let mut parsed = TsFactMap::default();
        let mut frontier = initial_frontier;
        let mut first_round = true;
        while !frontier.is_empty() && crate::invocation::check_timeout().is_ok() {
            if !first_round {
                probe
                    .session
                    .record_work("graph.skipped_import_probes", frontier.len() as u64);
            }
            first_round = false;
            let found: BTreeSet<PathBuf> = frontier
                .par_iter()
                .flat_map_iter(|path| {
                    let file = parsed
                        .get_ts_facts(path)
                        .or_else(|| facts.get_ts_facts(path));
                    file.map_or_else(Vec::new, |file| {
                        skipped_targets(path, file, self, &resolver, &prefilter, &probe)
                    })
                })
                .collect();
            frontier = found
                .into_iter()
                .filter(|path| admitted.insert(path.clone()))
                .collect();
            let unparsed: Vec<PathBuf> = frontier
                .iter()
                .filter(|path| facts.get_ts_facts(path).is_none())
                .cloned()
                .collect();
            if !unparsed.is_empty() {
                parsed.extend(collect(&unparsed));
            }
        }
        // The loop stops early and `collect` drops files once time is up.
        crate::invocation::check_timeout()?;
        if admitted.is_empty() {
            self.mark_skipped_probed();
            return Ok(None);
        }
        probe
            .session
            .record_work("graph.skipped_files_admitted", admitted.len() as u64);
        let admitted: Vec<PathBuf> = admitted.into_iter().collect();
        let source = self.skipped.source.clone();
        let tiers = std::sync::Arc::clone(self.get_or_init_tiers(probe.session));
        *self = tiers.ordinary.with_files(&admitted);
        self.mark_tiered(source, tiers);
        Ok(Some(parsed))
    }
}

include!("skipped_imports_scan.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "tests/skipped_imports.rs"]
mod tests;
