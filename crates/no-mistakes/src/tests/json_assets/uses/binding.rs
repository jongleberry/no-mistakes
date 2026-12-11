// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::ts_source::json_key_uses::{Binding, JsonKeyUseIndex};
use std::collections::HashSet;
use std::path::Path;

#[derive(PartialEq, Eq)]
pub(super) enum ReadBinding {
    Ordinary,
    Derived,
    Other,
    Unknown,
}

impl ReadBinding {
    fn is_reader(&self) -> bool {
        matches!(self, Self::Ordinary | Self::Derived)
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

fn export_binding(index: &JsonKeyUseIndex, file: &Path, name: &str) -> Option<Binding> {
    index.with_uses(file, |uses| uses.exports.get(name).cloned())?
}

/// Follow the graph's resolved module targets. A local symbol is meaningful
/// only in its defining file, where catalog references were recorded.
pub(super) fn reads_asset<'a>(
    graph: &'a DepGraph,
    index: &JsonKeyUseIndex,
    asset: &Path,
    mut file: &'a Path,
    mut binding: Binding,
) -> ReadBinding {
    let mut seen = HashSet::new();
    let mut reader = ReadBinding::Ordinary;
    loop {
        match binding {
            Binding::Local(symbol) => {
                return match index.with_uses(file, |uses| uses.assets.read_by(asset, symbol)) {
                    Some(true) => reader,
                    Some(false) => ReadBinding::Other,
                    None => ReadBinding::Unknown,
                }
            }
            Binding::Import { source, name } => {
                let Some(target) = graph.resolved_import_file(file, &source) else {
                    return ReadBinding::Unknown;
                };
                let Some(exported) = export_binding(index, target, &name) else {
                    return ReadBinding::Unknown;
                };
                if !seen.insert((target, name)) {
                    return ReadBinding::Unknown;
                }
                binding = exported;
                file = target;
            }
            Binding::Derived(origin) => {
                reader = ReadBinding::Derived;
                binding = *origin;
            }
            Binding::Unresolved => return ReadBinding::Unknown,
        }
    }
}
