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
    pub(super) fn is_reader(&self) -> bool {
        matches!(self, Self::Ordinary | Self::Derived)
    }
}

pub(super) fn export_binding(index: &JsonKeyUseIndex, file: &Path, name: &str) -> Option<Binding> {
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
