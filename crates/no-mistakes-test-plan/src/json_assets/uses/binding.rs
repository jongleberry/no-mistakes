use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::ts_source::json_key_uses::{Binding, JsonKeyUseIndex};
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

pub mod exports;
use exports::{export_candidates, visible_exports};

enum Pending<'a> {
    Export(&'a Path, Binding, ReadBinding),
    Namespace(&'a Path),
    Finish(&'a Path, String),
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
    let mut active = HashSet::new();
    let mut completed = HashSet::new();
    let mut seen_namespaces = HashSet::new();
    let mut reliable = true;
    while let Some(item) = pending.pop() {
        let (file, binding, reader) = match item {
            Pending::Export(file, binding, reader) => (file, binding, reader),
            Pending::Namespace(file) => {
                if seen_namespaces.insert(file) {
                    let (exports, complete) = visible_exports(graph, index, file);
                    reliable &= complete;
                    pending.extend(exports.into_iter().map(|(file, binding)| {
                        Pending::Export(file, binding, ReadBinding::OpaqueReader)
                    }));
                }
                continue;
            }
            Pending::Finish(target, name) => {
                let key = (target, name);
                active.remove(&key);
                completed.insert(key);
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
                // A completed branch did not reach a reader (we return on
                // the first one). Only an active back edge is uncertain.
                let key = (target, name.clone());
                if completed.contains(&key) {
                    continue;
                }
                if !active.insert(key) {
                    reliable = false;
                    continue;
                }
                let (candidates, complete) = export_candidates(graph, index, target, &name);
                pending.push(Pending::Finish(target, name));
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
