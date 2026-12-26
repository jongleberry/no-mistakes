use super::{
    for_each_import_operation, module_references, path_has_admittable_dir, vitest_import_calls,
    GraphFiles, GraphImportResolver, ImportKind, ImportResolution, SkippedPreFilter, TsConfig,
    TsFactLookup, TsFactMap, TsFileFacts,
};
use crate::integration_tests::test_config::jest::mapper::{
    apply_compiled_mapper, resolve_path_with_extensions, CompiledModuleNameMapping,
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
    /// Try replacements in Jest order, including eligible skipped files before
    /// moving on to the next replacement. Only the winning path joins the graph.
    pub(crate) fn jest_mapped_target(
        &self,
        mapper: &[CompiledModuleNameMapping],
        specifier: &str,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Option<PathBuf> {
        apply_compiled_mapper(mapper, specifier)
            .into_iter()
            .find_map(|mapped| {
                resolve_path_with_extensions(Path::new(&mapped), |path| {
                    self.visible_path(path).is_some()
                        || (path_has_admittable_dir(
                            self.skipped_root(),
                            path,
                            self.candidate_dir_mask(),
                        ) && self
                            .get_or_init_tiers(session)
                            .reachable
                            .contains_visible(path))
                })
            })
    }

    /// Cheap sequential check over import texts only: returns `true` when at
    /// least one non-computed import may target a built-in skipped folder.
    /// Builds no resolver, allocates no candidate list, and records probes.
    pub(crate) fn has_any_skipped_import_candidate(
        &self,
        probe: &SkippedImportProbe<'_>,
        facts: &dyn TsFactLookup,
    ) -> bool {
        if self.is_skipped_tiered_or_probed() || !self.has_skipped_candidates() {
            return false;
        }
        let prefilter = SkippedPreFilter::new(
            self.skipped_root(),
            self.candidate_dir_mask(),
            probe.tsconfig,
            probe.tsconfig_catalog,
        );
        probe
            .session
            .record_work("graph.skipped_import_probes", self.indexable.len() as u64);
        self.indexable.iter().any(|path| {
            let Some(file) = facts.get_ts_facts(path) else {
                return false;
            };
            let in_skipped_dir = path_has_admittable_dir(prefilter.root, path, prefilter.dir_mask);
            file_has_candidate_specifier(file, path, in_skipped_dir, &prefilter, probe.workspace)
        })
    }

    /// Admit the files in built-in skipped folders that analyzed files import,
    /// and then the ones those import, until nothing is added. `facts` must
    /// cover this universe; `collect` parses each admitted file once. Returns
    /// the facts of the files it parsed, or `None` when nothing was admitted.
    /// A timeout is an error and leaves this universe as it was.
    pub(crate) fn admit_skipped_imports(
        &mut self,
        probe: SkippedImportProbe<'_>,
        facts: &dyn TsFactLookup,
        collect: impl Fn(&[PathBuf]) -> TsFactMap,
    ) -> Result<Option<TsFactMap>> {
        self.admit_skipped_imports_with_jest(probe, facts, &[], collect)
    }

    pub(crate) fn admit_skipped_imports_with_jest(
        &mut self,
        probe: SkippedImportProbe<'_>,
        facts: &dyn TsFactLookup,
        jest: &[Vec<CompiledModuleNameMapping>],
        collect: impl Fn(&[PathBuf]) -> TsFactMap,
    ) -> Result<Option<TsFactMap>> {
        if self.is_skipped_tiered_or_probed() || !self.has_skipped_candidates() {
            return Ok(None);
        }
        // A Jest alias need not mention the directory it maps into.
        if jest.is_empty() && !self.has_any_skipped_import_candidate(&probe, facts) {
            self.mark_skipped_probed();
            return Ok(None);
        }
        let prefilter = SkippedPreFilter::new(
            self.skipped_root(),
            self.candidate_dir_mask(),
            probe.tsconfig,
            probe.tsconfig_catalog,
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
        let mut frontier = self.indexable.as_ref().clone();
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
                        skipped_targets(path, file, self, &resolver, &prefilter, &probe, jest)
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
