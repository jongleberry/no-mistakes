use super::{
    for_each_import_operation, module_references, vitest_import_calls, GraphFiles,
    GraphImportResolver, ImportKind, ImportResolution, SkippedTiers, TsConfig, TsFactMap,
    TsFactLookup, TsFileFacts,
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
        if self.skipped.tiered || self.skipped.probed {
            return Ok(None);
        }
        let Some(view) = self.lazy_view() else {
            return Ok(None);
        };
        let tiers = self.tiers();
        let resolver = GraphImportResolver::new(
            probe.tsconfig,
            probe.tsconfig_catalog,
            &view,
            None,
            probe.import_resolution_cache,
            probe.session,
        );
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
                    let file = parsed.get_ts_facts(path).or_else(|| facts.get_ts_facts(path));
                    file.map_or_else(Vec::new, |file| {
                        skipped_targets(path, file, &resolver, probe.workspace, &tiers)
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
        *self = tiers.ordinary.with_files(&admitted);
        self.mark_tiered(candidates, tiers);
        Ok(Some(parsed))
    }
}

/// The targets of one file's imports that only a skipped folder holds.
fn skipped_targets(
    path: &Path,
    facts: &TsFileFacts,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    tiers: &SkippedTiers,
) -> Vec<PathBuf> {
    let mut targets = Vec::new();
    let mut probe = |specifier: &str, kind: ImportKind| {
        let found =
            resolver.classify_import(specifier, path, workspace, &tiers.reachable, kind);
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
                probe(&imp.specifier, imp.kind);
            }
        });
    }
    for call in vitest_import_calls(facts) {
        if !call.computed {
            probe(call.specifier, ImportKind::Dynamic);
        }
    }
    targets
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "tests/skipped_imports.rs"]
mod tests;
