use super::{DiscoveredTests, TestExecutionTarget};
use crate::codebase::testing_analysis::discovered_tests::DiscoveryProjectWarning;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The modules that the root's `go.work` lists.
pub(super) type GoWork = BTreeSet<RepoPath>;

/// Go uses this file whether or not the config sets `tests.go.workspace`.
pub(super) fn read_go_work(root: &Path, sources: &SourceStore) -> Option<GoWork> {
    let path = RepoPath::resolve_os_path(root, "go.work");
    crate::config::v2::go_work_modules(&sources.read_path(&path).ok()?)
}

/// Make every Go command run from `root`.
///
/// Go looks for `go.mod` from the folder it runs in, so a module in a subfolder
/// needs `-C`, unless the root's `go.work` lists it. The nearest `go.mod`
/// decides, because `tests.go.modules` can leave a module out. Go refuses a
/// module that an existing `go.work` leaves out, so its tests get a warning.
pub(super) fn run_from_root(
    discovered: &mut DiscoveredTests,
    root: &Path,
    visible_paths: &[PathBuf],
    go_work: Option<&GoWork>,
) {
    let modules: BTreeSet<_> = visible_paths
        .iter()
        .filter(|path| path.file_name().is_some_and(|name| name == "go.mod"))
        .filter_map(|path| folder_of(root, path))
        .collect();
    for (path, targets) in &mut discovered.targets_by_path {
        let Some(package) = folder_of(root, path) else {
            continue;
        };
        for target in &mut *targets {
            let module = owner(&package, &modules, target.config.as_deref())
                .filter(|module| !go_work.is_some_and(|listed| listed.contains(module)));
            let Some(module) = module else {
                continue;
            };
            run_in(target, &module, &package);
            if go_work.is_some() {
                let warning = not_listed(&module);
                discovered.command_warnings.insert(path.clone(), warning);
            }
        }
        targets.sort();
        targets.dedup();
    }
}

fn not_listed(module: &RepoPath) -> DiscoveryProjectWarning {
    DiscoveryProjectWarning {
        r#type: "go-module-not-in-go-work".into(),
        file: "go.work".into(),
        message: format!(
            "the root `go.work` does not list the module `{}`, so Go refuses the test command of \
             its packages; add a `use` entry for it, or set `GOWORK=off` when you run the command",
            module.display_or_dot()
        ),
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
