//! Cargo-specific uncertainty that depends on other packages' parsed facts.
use super::super::{syntax, Package, WorkspaceDepGraph};
use super::{find_owner, FxHashMap, Path, PathBuf, TargetOwners};
use crate::fx::{fx_map, PathSet};

pub(super) fn bench_only_set(
    enabled: bool,
    bench_reached: PathSet,
    non_bench_reached: &PathSet,
) -> PathSet {
    if !enabled {
        return PathSet::default();
    }
    bench_reached
        .into_iter()
        .filter(|path| !non_bench_reached.contains(path))
        .collect()
}

pub(super) fn is_non_test_bench_target(
    target: &Path,
    owner: &Path,
    packages: &FxHashMap<PathBuf, Package>,
    graph: &WorkspaceDepGraph,
    failed_manifests_empty: bool,
) -> bool {
    failed_manifests_empty
        && packages
            .get(owner)
            .is_some_and(|pkg| pkg.is_non_test_bench_root(target, owner))
        && !graph.packages.get(owner).is_some_and(|meta| {
            meta.targets.iter().any(|entry| entry.entry == target)
                || meta.build_script.as_deref() == Some(target)
        })
}

pub(super) fn check<'a>(
    files: &FxHashMap<&'a Path, Option<syntax::Parsed>>,
    owners: &TargetOwners,
    packages: &FxHashMap<PathBuf, Package>,
    graph: &WorkspaceDepGraph,
    bench_only: &PathSet,
    shadowed: &mut FxHashMap<&'a Path, usize>,
) {
    // Visit every attachment before files without a unique owner are set aside.
    let attached = files
        .iter()
        .filter(|(file, _)| !bench_only.contains(**file))
        .filter_map(|(&file, parsed)| {
            let source = parsed.as_ref()?;
            let dirs = owners.files.get(file);
            let fallback = dirs
                .is_none()
                .then(|| find_owner(file, owners, packages))
                .flatten();
            let dirs = dirs
                .into_iter()
                .flatten()
                .map(PathBuf::as_path)
                .chain(fallback);
            Some(dirs.map(move |owner| (file, owner, source)))
        })
        .flatten();
    // Without type information we cannot exclude a local implementation
    // or one supplied by a workspace dependency.
    let mut implicit = PathSet::default();
    let mut writers = PathSet::default();
    let mut formatters = PathSet::default();
    for (_, owner, source) in attached.clone() {
        // A helper can dispatch to a trait implementation in another file
        // without naming it. This includes operators, coercions and Drop.
        // An opaque item can generate such an implementation too.
        if (source.has_trait_impl || source.opaque_item) && !implicit.contains(owner) {
            implicit.extend(graph.transitive_dependents(owner));
        }
        if source.formatting.formatter && !formatters.contains(owner) {
            formatters.extend(graph.transitive_dependents(owner));
        }
        if source.formatting.writer && !writers.contains(owner) {
            writers.extend(graph.transitive_dependents(owner));
        }
    }
    let mut aliases = fx_map();
    for (dependency, consumers) in &graph.reverse_deps {
        let Some(meta) = graph.packages.get(dependency) else {
            continue;
        };
        if meta.library_name == "anyhow"
            || syntax::macros::ROOTS.contains(&meta.library_name.as_str())
        {
            for consumer in consumers {
                aliases
                    .entry(consumer.as_path())
                    .or_insert_with(Vec::new)
                    .push(&meta.library_name);
            }
        }
    }
    for (file, owner, source) in attached {
        let shadow = aliases
            .get(owner)
            .into_iter()
            .flatten()
            .filter_map(|name| {
                if *name == "anyhow" {
                    source.origins.errors
                } else {
                    source.macro_names.get(*name).copied()
                }
            })
            .min();
        let reachable =
            |set: &PathSet| set.contains(owner) || (graph.dependency_overrides && !set.is_empty());
        let argument = source
            .origins
            .assertions
            .into_iter()
            .chain(source.origins.errors)
            .filter(|_| reachable(&implicit));
        let write = source.formatting.write_line.filter(|_| reachable(&writers));
        let format = source
            .formatting
            .format_line
            .filter(|_| reachable(&formatters));
        if let Some(line) = shadow
            .into_iter()
            .chain(argument)
            .chain(write)
            .chain(format)
            .min()
        {
            let first = shadowed.entry(file).or_insert(line);
            *first = (*first).min(line);
        }
    }
}
