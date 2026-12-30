use super::super::{Dependency, PackageNode, RULE_ID};
use super::paths::importer_key;
use no_mistakes_core::codebase::workspaces;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) fn build_nodes<I>(
    lockfile_root: &Path,
    importers: &BTreeMap<String, I>,
    workspace: &workspaces::WorkspaceMap,
    manifest_nodes: &BTreeMap<String, PackageNode>,
    start_packages: &[String],
    mut deps_for: impl FnMut(
        &I,
        &BTreeMap<PathBuf, String>,
        &BTreeSet<String>,
        &PackageNode,
    ) -> Vec<Dependency>,
) -> Result<BTreeMap<String, PackageNode>, String> {
    let package_by_name: BTreeMap<String, _> = workspace
        .packages
        .iter()
        .map(|package| (package.name.clone(), package))
        .collect();
    let workspace_names: BTreeSet<String> = package_by_name.keys().cloned().collect();
    let package_by_dir: BTreeMap<PathBuf, String> = workspace
        .packages
        .iter()
        .map(|package| (package.dir.clone(), package.name.clone()))
        .collect();
    let mut nodes = BTreeMap::new();
    let mut queued = BTreeSet::new();
    let mut queue = VecDeque::new();
    for package in start_packages {
        if manifest_nodes.contains_key(package) && queued.insert(package.clone()) {
            queue.push_back(package.clone());
        }
    }
    while let Some(package_name) = queue.pop_front() {
        let package = package_by_name[&package_name];
        let key = importer_key(lockfile_root, &package.dir);
        let Some(importer) = importers.get(&key) else {
            return Err(format!(
                "{RULE_ID}: lockfile is missing importer for workspace package '{}'",
                package.name
            ));
        };
        let manifest = package.dir.join("package.json");
        let deps = deps_for(
            importer,
            &package_by_dir,
            &workspace_names,
            &manifest_nodes[&package_name],
        );
        for dep in &deps {
            if let Some(workspace_dep) = dep.workspace_name.as_ref() {
                if workspace_names.contains(workspace_dep) && queued.insert(workspace_dep.clone()) {
                    queue.push_back(workspace_dep.clone());
                }
            }
        }
        nodes.insert(package_name, PackageNode { manifest, deps });
    }
    Ok(nodes)
}

pub(super) fn sort_and_dedup(deps: &mut Vec<Dependency>) {
    deps.sort_by(|a, b| {
        a.name
            .cmp(&b.name)
            .then(a.resolved_name.cmp(&b.resolved_name))
            .then(a.field.cmp(&b.field))
    });
    deps.dedup();
}
