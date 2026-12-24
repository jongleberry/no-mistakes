use super::{DiscoveryRequest, TestExecutionTarget};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::go_work_modules;
use no_mistakes_invocation::RepoPath;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Make every Go command run from the root.
///
/// Go looks for `go.mod` from the folder it runs in, so a module in a subfolder
/// needs `-C`, unless the root's `go.work` lists it. The nearest `go.mod`
/// decides, because `tests.go.modules` can leave a module out.
pub(super) fn name_module_folders(
    request: DiscoveryRequest<'_>,
    targets_by_path: &mut BTreeMap<PathBuf, BTreeSet<TestExecutionTarget>>,
) {
    if targets_by_path.is_empty() {
        return;
    }
    let root = request.root;
    let modules: BTreeSet<_> = request
        .visible_paths
        .iter()
        .filter(|path| path.file_name().is_some_and(|name| name == "go.mod"))
        .filter_map(|path| folder_of(root, path))
        .collect();
    let in_go_work = go_work_modules(root);
    for (path, targets) in targets_by_path {
        let Some(package) = folder_of(root, path) else {
            continue;
        };
        *targets = std::mem::take(targets)
            .into_iter()
            .map(|mut target| {
                let module = owner(&package, &modules, target.config.as_deref());
                if let Some(module) = module.filter(|module| !in_go_work.contains(module)) {
                    run_in(&mut target, &module, &package);
                }
                target
            })
            .collect();
    }
}

fn folder_of(root: &Path, file: &Path) -> Option<RepoPath> {
    RepoPath::parse(&relative_slash_path(root, file))
        .ok()?
        .parent()
}

fn owner(
    package: &RepoPath,
    modules: &BTreeSet<RepoPath>,
    configured: Option<&str>,
) -> Option<RepoPath> {
    std::iter::successors(Some(package.clone()), RepoPath::parent)
        .find(|folder| modules.contains(folder))
        .or_else(|| RepoPath::parse(configured?).ok())
        .filter(|module| module.contains(package))
}

fn run_in(target: &mut TestExecutionTarget, module: &RepoPath, package: &RepoPath) {
    if module.is_root() {
        return;
    }
    let inside = package.as_str()[module.as_str().len()..].trim_start_matches('/');
    let inside = if inside.is_empty() { "." } else { inside };
    // `-C` must be the first flag.
    target.base_command = ["go", "-C", module.as_str(), "test"]
        .map(str::to_string)
        .to_vec();
    target.runner_args = vec![format!("./{inside}")];
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
