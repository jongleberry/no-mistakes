use super::{Binding, DepGraph, HashSet, JsonKeyUseIndex, Path};
use std::collections::BTreeSet;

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
    for source in sources {
        if let Some(target) = graph.resolved_import_file(file, source) {
            pending.push(target);
        } else if !graph.is_external_node_builtin(file, source) {
            complete = false;
        }
    }
    complete
}

/// Discover names across plain stars, then resolve each through the same
/// precedence rules as a named import. Namespace stars are explicit bindings.
pub(super) fn visible_exports<'a>(
    graph: &'a DepGraph,
    index: &JsonKeyUseIndex,
    target: &'a Path,
) -> (Vec<(&'a Path, Binding)>, bool) {
    let mut names = BTreeSet::new();
    let mut pending = vec![target];
    let mut seen = HashSet::new();
    let mut complete = true;
    while let Some(file) = pending.pop() {
        if !seen.insert(file) {
            continue;
        }
        complete &= index
            .with_uses(file, |uses| {
                names.extend(
                    uses.exports
                        .keys()
                        .filter(|name| file == target || *name != "default")
                        .cloned(),
                );
                extend_stars(graph, file, &uses.star_exports, &mut pending)
            })
            .unwrap_or(false);
    }
    let mut visible = Vec::new();
    for name in names {
        let (bindings, resolved) = export_candidates(graph, index, target, &name);
        complete &= resolved;
        visible.extend(bindings);
    }
    (visible, complete)
}
