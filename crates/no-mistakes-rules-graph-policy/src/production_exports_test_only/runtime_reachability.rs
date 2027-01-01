use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId, UnreadGlob};
use no_mistakes_core::codebase::queries::glob_may_load;
use no_mistakes_core::codebase::ts_symbols::ExportKind;
use no_mistakes_core::fx::FxHashSet;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub(super) fn is_runtime_resolved_unknown(reason: &str) -> bool {
    reason.starts_with("Runtime-resolved import")
}

fn is_unread_glob(reason: &str) -> bool {
    reason.starts_with("Runtime-resolved import.meta.glob")
}

/// Files production can load, plus whether an unresolved import in that set
/// might load something else.
pub(super) struct ProductionReachability {
    reachable: FxHashSet<PathBuf>,
    open: bool,
}

impl ProductionReachability {
    pub(super) fn collect(
        graph: &DepGraph,
        facts: &CheckFactMap,
        production: impl Fn(&Path) -> bool,
        incomplete: &[(PathBuf, usize, String)],
    ) -> Self {
        let mut reachable = FxHashSet::default();
        let mut roots = Vec::new();
        for file in facts.graph_file_universe() {
            if production(file) {
                reachable.insert(file.clone());
                roots.push(NodeId::file(file));
            }
        }
        // Resolved loads only. A computed import has no target edge; `open`
        // covers every runtime unknown but an unread glob (see `unread_glob`).
        let allowed: HashSet<EdgeKind> = [
            EdgeKind::Import,
            EdgeKind::DynamicImport,
            EdgeKind::ConditionalDynamicImport,
            EdgeKind::Require,
            EdgeKind::ConditionalRequire,
            EdgeKind::WorkspaceImport,
            EdgeKind::SymbolImportUnknown,
        ]
        .into();
        for entry in graph.deps_of(&roots, None, Some(&allowed)) {
            if let Some(path) = entry.node.as_file() {
                reachable.insert(path.to_path_buf());
            }
        }
        let open = incomplete.iter().any(|(file, _, reason)| {
            is_runtime_resolved_unknown(reason)
                && !is_unread_glob(reason)
                && reachable.contains(file)
        });
        Self { reachable, open }
    }

    /// A glob outside production is no production use, whatever else is open.
    pub(super) fn reports(&self, file: &Path, reason: &str) -> bool {
        (self.open && !is_unread_glob(reason)) || self.reachable.contains(file)
    }

    /// The first production glob whose unread part may load one of `exports`.
    pub(super) fn unread_glob<'graph>(
        &self,
        graph: &'graph DepGraph,
        exports: &BTreeSet<NodeId>,
        kind: &ExportKind,
    ) -> Option<&'graph UnreadGlob> {
        // A glob loads values, never a type.
        if matches!(kind, ExportKind::TypeAlias | ExportKind::Interface) {
            return None;
        }
        let globs = graph.unread_globs().iter();
        globs
            .filter(|unread| self.reachable.contains(&unread.importer))
            .filter(|unread| {
                let mut exports = exports.iter().filter_map(NodeId::as_symbol);
                exports.any(|(file, name)| {
                    file != unread.importer
                        && unread
                            .glob
                            .import_name
                            .as_ref()
                            .is_none_or(|used| used == name)
                        && glob_may_load(&unread.importer, &unread.glob, file)
                })
            })
            .min_by_key(|unread| (&unread.importer, unread.glob.line))
    }
}
