// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::ts_source::json_key_uses::{Binding, JsonKeyUseIndex};
use std::collections::HashSet;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ReadBinding {
    Ordinary,
    Derived { member: bool },
    OpaqueReader,
    Other,
    Unknown,
}

impl ReadBinding {
    fn is_reader(&self) -> bool {
        matches!(
            self,
            Self::Ordinary | Self::Derived { .. } | Self::OpaqueReader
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
    read_bindings(graph, index, asset, Pending::Namespace(target)).is_reader()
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

enum Pending<'a> {
    Export(&'a Path, Binding, ReadBinding),
    Namespace(&'a Path),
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
    read_bindings(
        graph,
        index,
        asset,
        Pending::Export(file, binding, ReadBinding::Ordinary),
    )
}

fn read_bindings<'a>(
    graph: &'a DepGraph,
    index: &JsonKeyUseIndex,
    asset: &Path,
    initial: Pending<'a>,
) -> ReadBinding {
    let mut pending = vec![initial];
    let mut seen_imports = HashSet::new();
    let mut seen_namespaces = HashSet::new();
    let mut reliable = true;
    while let Some(item) = pending.pop() {
        let (file, binding, reader) = match item {
            Pending::Export(file, binding, reader) => (file, binding, reader),
            Pending::Namespace(file) => {
                if seen_namespaces.insert(file) {
                    index.with_uses(file, |uses| {
                        pending.extend(uses.star_exports.iter().filter_map(|source| {
                            graph
                                .resolved_import_file(file, source)
                                .map(Pending::Namespace)
                        }));
                        pending.extend(uses.exports.values().cloned().map(|binding| {
                            Pending::Export(file, binding, ReadBinding::OpaqueReader)
                        }));
                    });
                }
                continue;
            }
        };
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
                if !seen_imports.insert((target, name.clone())) {
                    reliable = false;
                    continue;
                }
                let candidates = export_candidates(graph, index, target, &name);
                if candidates.is_empty() {
                    reliable = false;
                }
                let next = if candidates.len() > 1 {
                    ReadBinding::OpaqueReader
                } else {
                    reader
                };
                pending.extend(
                    candidates
                        .into_iter()
                        .map(|(file, binding)| Pending::Export(file, binding, next)),
                );
            }
            Binding::Derived { origin, member } => {
                let next = match reader {
                    ReadBinding::OpaqueReader => reader,
                    ReadBinding::Derived { member: previous } => ReadBinding::Derived {
                        member: member || previous,
                    },
                    _ => ReadBinding::Derived { member },
                };
                pending.push(Pending::Export(file, *origin, next));
            }
            Binding::Namespace(source) => {
                if let Some(target) = graph.resolved_import_file(file, &source) {
                    pending.push(Pending::Namespace(target));
                } else {
                    reliable = false;
                }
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
