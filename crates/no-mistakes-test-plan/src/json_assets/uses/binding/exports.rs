use super::{Binding, DepGraph, HashSet, JsonKeyUseIndex, Path};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Search only unshadowed named exports. A plain star cannot supply default
/// and an explicit export ends the search along its branch.
pub(super) fn export_candidates<'a>(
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
                    return extend_stars(graph, file, &uses.star_exports, &mut pending);
                }
                true
            })
            .unwrap_or(false);
    }
    (candidates, complete)
}

fn extend_stars<'a>(
    graph: &'a DepGraph,
    file: &Path,
    sources: &BTreeSet<String>,
    pending: &mut Vec<&'a Path>,
) -> bool {
    let mut complete = true;
    #[cfg(any(test, feature = "test-support"))]
    STAR_EDGES.set(STAR_EDGES.get() + sources.len());
    for source in sources {
        if let Some(target) = graph.resolved_import_file(file, source) {
            pending.push(target);
        } else if !graph.is_external_node_builtin(file, source) {
            complete = false;
        }
    }
    complete
}

/// Resolve each star once. A name with one origin is visible by construction.
/// Only competing declarations need a check for shadowing along the paths back.
pub(super) fn visible_exports<'a>(
    graph: &'a DepGraph,
    index: &JsonKeyUseIndex,
    target: &'a Path,
) -> (Vec<(&'a Path, Binding)>, bool) {
    let mut names = BTreeMap::new();
    let mut parents: HashMap<_, Vec<_>> = HashMap::new();
    let mut pending = vec![target];
    let mut seen = HashSet::new();
    let mut complete = true;
    while let Some(file) = pending.pop() {
        if !seen.insert(file) {
            continue;
        }
        complete &= index
            .with_uses(file, |uses| {
                for (name, binding) in &uses.exports {
                    if file == target || name != "default" {
                        names
                            .entry(name.clone())
                            .or_insert_with(BTreeMap::new)
                            .insert(file, binding.clone());
                    }
                }
                let start = pending.len();
                let resolved = extend_stars(graph, file, &uses.star_exports, &mut pending);
                for &child in &pending[start..] {
                    parents.entry(child).or_default().push(file);
                }
                resolved
            })
            .unwrap_or(false);
    }
    let mut visible = Vec::new();
    for origins in names.into_values() {
        if origins.len() == 1 {
            visible.extend(origins);
        } else if let Some(binding) = origins.get(target) {
            // An explicit export at the namespace root masks every star path.
            visible.push((target, binding.clone()));
        } else {
            for (&origin, binding) in &origins {
                if reaches_namespace(origin, target, &origins, &parents) {
                    visible.push((origin, binding.clone()));
                }
            }
        }
    }
    (visible, complete)
}

// A competing declaration blocks only its own branch. Another path through
// a diamond can still expose the same origin, even in a cyclic barrel.
fn reaches_namespace<'a>(
    origin: &'a Path,
    target: &Path,
    origins: &BTreeMap<&Path, Binding>,
    parents: &HashMap<&Path, Vec<&'a Path>>,
) -> bool {
    #[cfg(any(test, feature = "test-support"))]
    WALKS.set(WALKS.get() + 1);
    let mut pending = vec![origin];
    let mut seen = HashSet::new();
    while let Some(file) = pending.pop() {
        if file == target {
            return true;
        }
        if seen.insert(file) {
            pending.extend(
                parents
                    .get(file)
                    .into_iter()
                    .flatten()
                    .copied()
                    .filter(|parent| !origins.contains_key(parent)),
            );
        }
    }
    false
}

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    static WALKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static STAR_EDGES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(any(test, feature = "test-support"))]
pub fn reset_walk_counters() {
    WALKS.set(0);
    STAR_EDGES.set(0);
}

#[cfg(any(test, feature = "test-support"))]
pub fn walk_count() -> usize {
    WALKS.get()
}

#[cfg(any(test, feature = "test-support"))]
pub fn star_edge_count() -> usize {
    STAR_EDGES.get()
}
