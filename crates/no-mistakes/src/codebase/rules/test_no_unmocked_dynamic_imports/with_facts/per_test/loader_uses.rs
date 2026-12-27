use super::super::super::runtime::{runtime_deps_excluding_mocks, Runtime};
use super::{DepGraph, HashSet, Path, PathBuf};
type Positions = Vec<(u32, u32)>;

pub(super) fn collect(
    graph: &DepGraph,
    runtime: Runtime<'_>,
    visible_files: &crate::fx::PathSet,
    file: &Path,
    mocks: &HashSet<PathBuf>,
    calls: &std::collections::BTreeMap<String, Positions>,
) -> std::collections::HashMap<PathBuf, Positions> {
    let mut uses = std::collections::HashMap::<PathBuf, Vec<(u32, u32)>>::new();
    for (specifier, offsets) in calls {
        let Some(loader) = graph.resolved_import_file(file, specifier) else {
            continue;
        };
        // A barrel or wrapper starts its deferred dependencies at the caller's site.
        let dependencies = runtime_deps_excluding_mocks(
            graph,
            runtime,
            loader.to_owned(),
            Some(visible_files),
            mocks,
        );
        for path in std::iter::once(loader.to_owned()).chain(dependencies) {
            uses.entry(path).or_default().extend_from_slice(offsets);
        }
    }
    uses
}
