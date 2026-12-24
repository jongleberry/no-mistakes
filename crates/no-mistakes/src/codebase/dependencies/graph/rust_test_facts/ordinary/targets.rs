use super::super::{modules, OrdinaryWorkspace};
use super::ExternalPaths;
use std::collections::BTreeSet;

pub(crate) fn target_files(
    workspace: &OrdinaryWorkspace,
    files: &[(std::path::PathBuf, ExternalPaths)],
    unread: &mut BTreeSet<std::path::PathBuf>,
) -> (crate::fx::PathSet, crate::fx::PathSet) {
    use crate::fx::{FxHashMap, FxHashSet, PathSet};
    let inventory: PathSet = files.iter().map(|(path, _)| path.clone()).collect();
    let declarations: FxHashMap<_, _> = files
        .iter()
        .map(|(path, links)| (path.as_path(), links))
        .collect();
    let mut builds = PathSet::default();
    let mut ordinary = PathSet::default();
    let mut visited = FxHashSet::default();
    let mut pending: Vec<_> = workspace
        .packages
        .values()
        .filter_map(|pkg| pkg.build_script.as_deref())
        .map(|path| (path, true, true))
        .collect();
    if pending.is_empty() {
        return (builds, ordinary);
    }
    let roots = workspace.target_roots.iter();
    pending.extend(roots.map(|path| (path.as_path(), true, false)));
    while let Some((file, directory_owned, build)) = pending.pop() {
        if !visited.insert((file, directory_owned, build)) {
            continue;
        }
        let reached = if build { &mut builds } else { &mut ordinary };
        reached.insert(file.to_owned());
        let Some((links, parsed)) = declarations
            .get(file)
            .and_then(|links| Some((links, links.parsed()?)))
        else {
            if build {
                unread.insert(file.to_owned());
            }
            continue;
        };
        if parsed.unjudgeable_include {
            unread.insert(file.to_owned());
        }
        for target in &links.includes {
            if workspace.owner_dir(target) == workspace.owner_dir(file) {
                // Rust resolves a fragment’s child modules beside the included file.
                if declarations
                    .get(target.as_path())
                    .is_some_and(|child| child.parsed().is_some())
                {
                    pending.push((target.as_path(), true, build));
                } else {
                    unread.insert(target.clone());
                }
            }
        }
        for module in &parsed.modules {
            if let Some(child) = modules::declared_file(file, module, &inventory, directory_owned) {
                if workspace.owner_dir(child) == workspace.owner_dir(file) {
                    pending.push((child, module.path.is_some(), build));
                }
            }
        }
    }
    (builds, ordinary)
}
