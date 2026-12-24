use super::{to_discovered, DiscoveredTests, DiscoveryRequest, TestExecutionTarget};
use crate::codebase::testing_analysis::discovered_tests::DiscoveryProjectWarning;
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_invocation::RepoPath;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Make every Go command run from the root.
///
/// Go looks for `go.mod` from the folder it runs in, so a module in a subfolder
/// needs `-C`, unless the root's `go.work` lists it. The nearest `go.mod`
/// decides, because `tests.go.modules` can leave a module out. Go refuses a
/// module that an existing `go.work` leaves out, so its tests get a warning.
pub(super) fn discovered_from_root(
    request: DiscoveryRequest<'_>,
    mut targets_by_path: BTreeMap<PathBuf, BTreeSet<TestExecutionTarget>>,
    used_fallback: bool,
) -> DiscoveredTests {
    let root = request.root;
    let modules: BTreeSet<_> = request
        .visible_paths
        .iter()
        .filter(|path| path.file_name().is_some_and(|name| name == "go.mod"))
        .filter_map(|path| folder_of(root, path))
        .collect();
    let go_work = request.config.tests.go.go_work.as_ref();
    let mut command_warnings = BTreeMap::new();
    for (path, targets) in &mut targets_by_path {
        let Some(package) = folder_of(root, path) else {
            continue;
        };
        *targets = std::mem::take(targets)
            .into_iter()
            .map(|mut target| {
                let module = owner(&package, &modules, target.config.as_deref())
                    .filter(|module| !go_work.is_some_and(|listed| listed.contains(module)));
                if let Some(module) = module {
                    run_in(&mut target, &module, &package);
                    if go_work.is_some() {
                        command_warnings.insert(path.clone(), not_listed(&module));
                    }
                }
                target
            })
            .collect();
    }
    DiscoveredTests {
        command_warnings,
        ..to_discovered(targets_by_path, used_fallback)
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
