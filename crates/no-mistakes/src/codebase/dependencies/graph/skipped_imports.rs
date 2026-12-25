use super::{
    for_each_import_operation, module_references, path_has_admittable_dir, vitest_import_calls,
    GraphFiles, ImportKind, ImportResolution, SkippedPreFilter, TsConfig, TsFactLookup, TsFactMap,
    TsFileFacts,
};
use crate::codebase::ts_resolver::ProjectImportResolver;
use anyhow::Result;
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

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
        if self.skipped.tiered || self.skipped.probed || !self.has_skipped_candidates() {
            return Ok(None);
        }
        let ordinary = ProjectImportResolver::new(
            probe.tsconfig,
            probe.tsconfig_catalog,
            self,
            probe.import_resolution_cache,
            probe.session,
        );
        let prefilter = SkippedPreFilter::new(
            self.skipped_root(),
            self.candidate_dir_mask(),
            probe.tsconfig,
            probe.tsconfig_catalog,
        );
        let skipped_resolver: OnceLock<ProjectImportResolver<'_>> = OnceLock::new();
        let mut admitted: BTreeSet<PathBuf> = BTreeSet::new();
        let mut parsed = TsFactMap::default();
        let mut frontier = self.indexable.as_ref().clone();
        while !frontier.is_empty() && crate::invocation::check_timeout().is_ok() {
            probe
                .session
                .record_work("graph.skipped_import_probes", frontier.len() as u64);
            let found: BTreeSet<PathBuf> = frontier
                .par_iter()
                .flat_map_iter(|path| {
                    let file = parsed
                        .get_ts_facts(path)
                        .or_else(|| facts.get_ts_facts(path));
                    file.map_or_else(Vec::new, |file| {
                        skipped_targets(
                            path,
                            file,
                            self,
                            &ordinary,
                            &prefilter,
                            &skipped_resolver,
                            &probe,
                        )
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
            self.skipped.probed = true;
            return Ok(None);
        }
        probe
            .session
            .record_work("graph.skipped_files_admitted", admitted.len() as u64);
        let admitted: Vec<PathBuf> = admitted.into_iter().collect();
        let candidates = std::sync::Arc::clone(&self.skipped.candidates);
        let tiers = self.tiers();
        *self = tiers.ordinary.with_files(&admitted);
        self.mark_tiered(candidates, tiers);
        Ok(Some(parsed))
    }
}

/// The targets of one file's imports that only a skipped folder holds.
fn skipped_targets<'a>(
    path: &Path,
    facts: &TsFileFacts,
    graph_files: &'a GraphFiles,
    ordinary: &ProjectImportResolver<'a>,
    prefilter: &SkippedPreFilter,
    skipped_resolver: &OnceLock<ProjectImportResolver<'a>>,
    probe: &SkippedImportProbe<'a>,
) -> Vec<PathBuf> {
    let in_skipped_dir = path_has_admittable_dir(prefilter.root, path, prefilter.dir_mask);
    let mut targets = Vec::new();
    let mut check = |specifier: &str, kind: ImportKind| {
        if !prefilter.may_target_skipped(
            specifier,
            path,
            in_skipped_dir,
            ordinary,
            Some(probe.workspace),
        ) {
            return;
        }
        if ordinary
            .classify_import(specifier, path, probe.workspace, graph_files, kind)
            .preferred_path()
            .is_some()
        {
            return;
        }
        let tiers = graph_files.get_or_init_tiers(probe.session);
        let second = skipped_resolver.get_or_init(|| {
            ProjectImportResolver::new(
                probe.tsconfig,
                probe.tsconfig_catalog,
                &tiers.reachable,
                Some(&tiers.cache),
                probe.session,
            )
        });
        let found =
            second.classify_import(specifier, path, probe.workspace, &tiers.reachable, kind);
        targets.extend(
            [found.resolver_path(), found.workspace_path()]
                .into_iter()
                .flatten()
                .filter_map(|target| tiers.reachable.visible_path(target))
                .filter(|target| !tiers.ordinary.contains_visible(target))
                .map(Path::to_path_buf),
        );
    };
    for extracted in module_references(facts) {
        for_each_import_operation(extracted, |imp| {
            if !imp.computed {
                check(&imp.specifier, imp.kind);
            }
        });
    }
    for call in vitest_import_calls(facts) {
        if !call.computed {
            check(call.specifier, ImportKind::Dynamic);
        }
    }
    targets
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "tests/skipped_imports.rs"]
mod tests;
