// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::ts_source::json_key_uses::{Binding, JsonKeyUseIndex};
use std::collections::HashSet;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ReadBinding {
    Ordinary,
    Derived { member: bool },
    AmbiguousReader,
    Other,
    Unknown,
}

impl ReadBinding {
    fn is_reader(&self) -> bool {
        matches!(
            self,
            Self::Ordinary | Self::Derived { .. } | Self::AmbiguousReader
        )
    }
}

/// An escaped module namespace makes every value export relevant, including
/// renamed readers and readers exposed via a star re-export.
pub(super) fn module_exposes_reader(
    graph: &DepGraph,
    index: &JsonKeyUseIndex,
    asset: &Path,
    target: &Path,
) -> bool {
    let mut pending = vec![target];
    let mut seen = HashSet::new();
    while let Some(file) = pending.pop() {
        if !seen.insert(file) {
            continue;
        }
        let has_reader = index.with_uses(file, |uses| {
            pending.extend(
                uses.star_exports
                    .iter()
                    .chain(&uses.namespace_exports)
                    .filter_map(|source| graph.resolved_import_file(file, source)),
            );
            uses.exports
                .values()
                .any(|binding| reads_asset(graph, index, asset, file, binding.clone()).is_reader())
        });
        if has_reader == Some(true) {
            return true;
        }
    }
    false
}

/// Search only unshadowed named exports. A plain star cannot supply default
/// and an explicit export ends the search along its branch.
fn export_candidates<'a>(
    graph: &'a DepGraph,
    index: &JsonKeyUseIndex,
    target: &'a Path,
    name: &str,
) -> Vec<(&'a Path, Binding)> {
    let mut candidates = Vec::new();
    let mut pending = vec![target];
    let mut seen = HashSet::new();
    while let Some(file) = pending.pop() {
        if !seen.insert(file) {
            continue;
        }
        index.with_uses(file, |uses| {
            if let Some(binding) = uses.exports.get(name) {
                candidates.push((file, binding.clone()));
            } else if name != "default" {
                pending.extend(
                    uses.star_exports
                        .iter()
                        .filter_map(|source| graph.resolved_import_file(file, source)),
                );
            }
        });
    }
    candidates
}

/// Follow the graph's resolved module targets. A local symbol is meaningful
/// only in its defining file, where catalog references were recorded.
pub(super) fn reads_asset<'a>(
    graph: &'a DepGraph,
    index: &JsonKeyUseIndex,
    asset: &Path,
    file: &'a Path,
    binding: Binding,
) -> ReadBinding {
    let mut pending = vec![(file, binding, ReadBinding::Ordinary)];
    let mut seen = HashSet::new();
    let mut reliable = true;
    while let Some((file, binding, reader)) = pending.pop() {
        match binding {
            Binding::Local(symbol) => {
                match index.with_uses(file, |uses| uses.assets.read_by(asset, symbol)) {
                    Some(true) => return reader,
                    Some(false) => {}
                    None => reliable = false,
                }
            }
            Binding::Import { source, name } => {
                let Some(target) = graph.resolved_import_file(file, &source) else {
                    reliable = false;
                    continue;
                };
                if !seen.insert((target, name.clone())) {
                    reliable = false;
                    continue;
                }
                let candidates = export_candidates(graph, index, target, &name);
                if candidates.is_empty() {
                    reliable = false;
                }
                let next = if candidates.len() > 1 {
                    ReadBinding::AmbiguousReader
                } else {
                    reader
                };
                pending.extend(
                    candidates
                        .into_iter()
                        .map(|(file, binding)| (file, binding, next)),
                );
            }
            Binding::Derived { origin, member } => {
                let next = match reader {
                    ReadBinding::AmbiguousReader => reader,
                    ReadBinding::Derived { member: previous } => ReadBinding::Derived {
                        member: member || previous,
                    },
                    _ => ReadBinding::Derived { member },
                };
                pending.push((file, *origin, next));
            }
            Binding::Unresolved => reliable = false,
        }
    }
    if reliable {
        ReadBinding::Other
    } else {
        ReadBinding::Unknown
    }
}
