use super::{ImportClassification, ImportKind, ImportResolution};
use crate::codebase::ts_resolver::VisiblePathLookup;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

// Symbol maps bind one file per local name. Only files that actually encounter
// a split package need a second projection of the same facts and cached lookups.
// Keeping the two maps separate also preserves namespace and barrel provenance.
pub(super) fn for_symbol_projections(
    resolver: &dyn ImportResolution,
    mut collect: impl FnMut(&dyn ImportResolution),
) {
    let mut projection = SymbolProjection::new(resolver, false);
    collect(&projection);
    if projection.split.load(Ordering::Relaxed) {
        projection.runtime = true;
        collect(&projection);
    }
}

struct SymbolProjection<'a> {
    resolver: &'a dyn ImportResolution,
    runtime: bool,
    split: AtomicBool,
}

impl<'a> SymbolProjection<'a> {
    fn new(resolver: &'a dyn ImportResolution, runtime: bool) -> Self {
        Self {
            resolver,
            runtime,
            split: AtomicBool::new(false),
        }
    }
}

// Module reads need only the runtime view. A second pass would repeat every read.
pub(super) fn module_read_resolver(resolver: &dyn ImportResolution) -> impl ImportResolution + '_ {
    SymbolProjection::new(resolver, true)
}

impl ImportResolution for SymbolProjection<'_> {
    fn classify_import(
        &self,
        source: &str,
        importer: &Path,
        workspace: &IndexedWorkspaceMap,
        visible: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        let found = self
            .resolver
            .classify_import(source, importer, workspace, visible, kind);
        if super::additional_workspace_runtime(&found, workspace, source, kind).is_some() {
            if self.runtime {
                return found.into_runtime_projection();
            }
            self.split.store(true, Ordering::Relaxed);
        }
        found
    }

    fn resolve(&self, source: &str, importer: &Path) -> Option<PathBuf> {
        self.resolver.resolve(source, importer)
    }

    fn resolution_candidates(&self, source: &str, importer: &Path) -> BTreeSet<PathBuf> {
        self.resolver.resolution_candidates(source, importer)
    }

    fn visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        self.resolver.visible_files()
    }

    fn matches_paths_alias(&self, source: &str, importer: &Path) -> bool {
        self.resolver.matches_paths_alias(source, importer)
    }

    fn verbatim_module_syntax(&self, importer: &Path) -> bool {
        self.resolver.verbatim_module_syntax(importer)
    }
}
