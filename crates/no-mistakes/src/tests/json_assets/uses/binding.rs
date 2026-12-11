// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::ts_source::json_key_uses::{Binding, JsonKeyUseIndex};
use std::collections::{BTreeSet, HashSet};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ReadBinding {
    Ordinary,
    Derived { member: bool },
    OpaqueReader,
    Other,
    Unknown,
}

/// An escaped module namespace makes every value export relevant, including
/// renamed readers and readers exposed via a star re-export.
pub(super) fn module_may_expose_reader(
    graph: &DepGraph,
    index: &JsonKeyUseIndex,
    asset: &Path,
    target: &Path,
) -> bool {
    read_bindings(graph, index, asset, Pending::Namespace(target)) != ReadBinding::Other
}

/// Search only unshadowed named exports. A plain star cannot supply default
/// and an explicit export ends the search along its branch.
fn export_candidates<'a>(
    graph: &'a DepGraph,
    index: &JsonKeyUseIndex,
    target: &'a Path,
    name: &str,
) -> (Vec<(&'a Path, Binding)>, bool) {
    let mut candidates = Vec::new();
    let mut pending = vec![target];
    let mut seen = HashSet::new();
    let mut complete = true;
    while let Some(file) = pending.pop() {
        if !seen.insert(file) {
            continue;
        }
        complete &= index
            .with_uses(file, |uses| {
                if let Some(binding) = uses.exports.get(name) {
                    candidates.push((file, binding.clone()));
                } else if name != "default" {
                    return extend_stars(
                        graph,
                        file,
                        &uses.star_exports,
                        &mut pending,
                        std::convert::identity,
                    );
                }
                true
            })
            .unwrap_or(false);
    }
    (candidates, complete)
}

fn extend_stars<'a, T>(
    graph: &'a DepGraph,
    file: &Path,
    sources: &BTreeSet<String>,
    pending: &mut Vec<T>,
    project: impl Fn(&'a Path) -> T,
) -> bool {
    let mut complete = true;
    for source in sources {
        if let Some(target) = graph.resolved_import_file(file, source) {
            pending.push(project(target));
        } else {
            complete = false;
        }
    }
    complete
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
                    reliable &= index
                        .with_uses(file, |uses| {
                            pending.extend(uses.exports.values().cloned().map(|binding| {
                                Pending::Export(file, binding, ReadBinding::OpaqueReader)
                            }));
                            extend_stars(
                                graph,
                                file,
                                &uses.star_exports,
                                &mut pending,
                                Pending::Namespace,
                            )
                        })
                        .unwrap_or(false);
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
                let (candidates, complete) = export_candidates(graph, index, target, &name);
                reliable &= complete && !candidates.is_empty();
                let next = if candidates.len() > 1 || !complete {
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
