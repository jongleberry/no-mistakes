use super::{DiscoveredTests, TestExecutionTarget};
use crate::codebase::testing_analysis::discovered_tests::DiscoveryProjectWarning;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[path = "go_commands_scope.rs"]
mod scope;
pub(super) use scope::ProjectScope;

/// The modules and local `replace` targets in the root's `go.work`, or why it cannot be read.
pub(super) type GoWork = Result<crate::config::v2::GoWorkFile, String>;

/// Go uses this file whether or not the config sets `tests.go.workspace`, and
/// also when Git ignores it. It says nothing in a repository without a module.
pub(super) fn read_go_work(
    root: &Path,
    visible_paths: &[PathBuf],
    sources: &SourceStore,
) -> Option<GoWork> {
    if !visible_paths.iter().any(|path| is_go_mod(path)) {
        return None;
    }
    let path = RepoPath::resolve_os_path(root, "go.work");
    match sources.read_path(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => Some(Err(error.to_string())),
        Ok(text) => {
            Some(crate::config::v2::go_work_file(&text).map_err(|error| format!("{error:#}")))
        }
    }
}

/// Drop Go tests excluded by `build`. Keep unreadable or malformed constraint files.
pub(super) fn retain_build_matching_tests(
    discovered: &mut DiscoveredTests,
    build: Option<&crate::config::v2::schema::GoBuild>,
    sources: &SourceStore,
) {
    let Some(build) = build else { return };
    let keep = |path: &PathBuf| {
        crate::codebase::lang_frontends::go_file_matches_build(path, build, sources) != Some(false)
    };
    discovered.tests.retain(&keep);
    discovered.targets_by_path.retain(|path, _| keep(path));
}

pub(super) fn finish(
    discovered: &mut DiscoveredTests,
    root: &Path,
    config: &crate::config::v2::schema::NoMistakesConfig,
    visible_paths: &[PathBuf],
    sources: Option<&SourceStore>,
    go_work: Option<&GoWork>,
) {
    if let Some(build) = config.tests.go.build.as_ref() {
        match sources {
            Some(store) => retain_build_matching_tests(discovered, Some(build), store),
            None => {
                let owned = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(
                    root,
                    visible_paths,
                );
                let store = owned.source_store_for(root);
                retain_build_matching_tests(discovered, Some(build), &store);
            }
        }
    }
    run_from_root(discovered, root, visible_paths, go_work);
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
        .filter(|path| is_go_mod(path))
        .filter_map(|path| folder_of(root, path))
        .collect();
    let listed = go_work
        .and_then(|go_work| go_work.as_ref().ok())
        .map(|file| &file.uses);
    for (path, targets) in &mut discovered.targets_by_path {
        let Some(package) = folder_of(root, path) else {
            continue;
        };
        if let Some(Err(error)) = go_work {
            let warning = unread(error);
            discovered.command_warnings.insert(path.clone(), warning);
        }
        for target in &mut *targets {
            let module = owner(&package, &modules, target.config.as_deref())
                .filter(|module| !listed.is_some_and(|listed| listed.contains(module)));
            let Some(module) = module else {
                continue;
            };
            run_in(target, &module, &package);
            if listed.is_some() {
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

fn unread(error: &str) -> DiscoveryProjectWarning {
    DiscoveryProjectWarning {
        r#type: "go-work-unreadable".into(),
        file: "go.work".into(),
        message: format!(
            "the root `go.work` cannot be read ({error}), and Go refuses every command while the \
             file is invalid; fix it, or set `GOWORK=off` when you run the command"
        ),
    }
}

fn is_go_mod(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "go.mod")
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
