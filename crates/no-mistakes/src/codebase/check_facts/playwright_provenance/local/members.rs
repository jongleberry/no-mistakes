//! Expand computed receivers into separate requests on the shared export graph.
//! An explicit export masks the same name on every star path below that barrel.
use super::{EdgeIndex, EdgeKind, ExportKey, FxHashMap, FxHashSet, COMPUTED, SEPARATOR};

pub(super) fn candidates(
    graph: &EdgeIndex<ExportKey, EdgeKind>,
    root: ExportKey,
) -> Vec<ExportKey> {
    if !root.name.contains(COMPUTED) {
        return vec![root];
    }
    let mut masks: FxHashMap<ExportKey, FxHashSet<String>> = FxHashMap::default();
    let mut stack = vec![(root, FxHashSet::default())];
    let mut selected = FxHashSet::default();
    while let Some((key, mut hidden)) = stack.pop() {
        if let Some(previous) = masks.get_mut(&key) {
            // Another path matters only when it exposes a previously hidden name.
            let before = previous.len();
            previous.retain(|name| hidden.contains(name));
            if previous.len() == before {
                continue;
            }
            hidden.clone_from(previous);
        } else {
            masks.insert(key.clone(), hidden.clone());
        }
        let Some(neighbors) = graph.forward_neighbors(&key) else {
            selected.insert(key);
            continue;
        };
        let mut inherited = hidden.clone();
        for (target, _) in neighbors {
            if target.file == key.file && target.name != key.name {
                let name = target.name.split(SEPARATOR).next().unwrap_or_default();
                inherited.insert(name.to_owned());
                if !hidden.contains(name) {
                    if target.name.contains(COMPUTED) {
                        stack.push((target.clone(), FxHashSet::default()));
                    } else {
                        selected.insert(target.clone());
                    }
                }
            }
        }
        inherited.insert("default".into());
        for (target, _) in neighbors {
            if target.file != key.file {
                stack.push((target.clone(), inherited.clone()));
            }
        }
    }
    let mut members: Vec<_> = selected.into_iter().collect();
    members.sort_unstable();
    members
}
