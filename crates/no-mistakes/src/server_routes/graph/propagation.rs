use super::{relative_string, Diagnostic};
use crate::server_routes::mounts::ResolvedMount;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

type Receiver = (PathBuf, String);

// Only a child of the omitted receiver loses its public path. A local
// registration can cross several bindings before it reaches a second file.
pub(super) fn apply(
    root: &Path,
    mounts: &[ResolvedMount],
    diagnostics: &mut [Diagnostic],
    seeds: Vec<Vec<Receiver>>,
) {
    if diagnostics.is_empty() {
        return;
    }
    let mut children = HashMap::<_, Vec<_>>::new();
    for m in mounts.iter().filter(|m| m.prefix.is_some()) {
        children
            .entry((m.parent_file.clone(), m.parent.clone()))
            .or_default()
            .push((m.child_file.clone(), m.child.clone()));
    }
    for (diagnostic, pending) in diagnostics.iter_mut().zip(seeds) {
        extend(root, &children, diagnostic, pending);
    }
}

fn extend(
    root: &Path,
    children: &HashMap<Receiver, Vec<Receiver>>,
    diagnostic: &mut Diagnostic,
    mut pending: Vec<Receiver>,
) {
    let mut seen = HashSet::new();
    let mut added = BTreeSet::new();
    while let Some(parent) = pending.pop() {
        if !seen.insert(parent.clone()) {
            continue;
        }
        for child in children.get(&parent).into_iter().flatten() {
            let file = relative_string(root, &child.0);
            if diagnostic.affected_files.insert(file.clone()) {
                added.insert(file);
            }
            pending.push(child.clone());
        }
    }
    for file in added {
        diagnostic.message.push_str(", ");
        diagnostic.message.push_str(&file);
    }
}
