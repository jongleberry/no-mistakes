use super::{DiscoveredTests, TestExecutionTarget};
use crate::codebase::lang_frontends::GoModuleBoundaries;
use crate::codebase::testing_analysis::discovered_tests::DiscoveryProjectWarning;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::integration_tests::types::ConfigProject;
use no_mistakes_invocation::RepoPath;
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The modules that the root's `go.work` lists, or why it cannot be read.
pub(super) type GoWork = Result<BTreeSet<RepoPath>, String>;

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
            Some(crate::config::v2::go_work_modules(&text).map_err(|error| format!("{error:#}")))
        }
    }
}

/// Precomputed Go module boundaries and project roots for one discovery pass.
pub(super) struct ProjectScope<'a> {
    state: Option<(Cow<'a, GoModuleBoundaries>, Vec<Option<PathBuf>>)>,
}

impl<'a> ProjectScope<'a> {
    pub(super) fn new(request: &super::DiscoveryRequest<'a>, projects: &[ConfigProject]) -> Self {
        if request.runner != super::TestRunner::Go {
            return Self { state: None };
        }
        let boundaries = match request.go_module_boundaries {
            Some(existing) => Cow::Borrowed(existing),
            None => Cow::Owned(GoModuleBoundaries::new(
                request.root,
                &request.config.tests.go.modules,
                request.visible_paths,
                None,
                None,
            )),
        };
        let roots = projects
            .iter()
            .map(|p| {
                p.scope
                    .as_deref()
                    .map(|s| normalize_path(&crate::config::resolve(request.root, Path::new(s))))
            })
            .collect();
        Self {
            state: Some((boundaries, roots)),
        }
    }

    pub(super) fn for_path(&self, path: &Path) -> Option<(PathBuf, Option<PathBuf>)> {
        let (boundaries, _) = self.state.as_ref()?;
        let normalized = normalize_path(path);
        let nearest = boundaries
            .nearest_manifest(&normalized)
            .map(Path::to_path_buf);
        Some((normalized, nearest))
    }

    pub(super) fn in_project(&self, file: Option<&(PathBuf, Option<PathBuf>)>, idx: usize) -> bool {
        let (Some((_, roots)), Some((norm, nearest))) = (self.state.as_ref(), file) else {
            return true;
        };
        roots[idx].as_deref().is_none_or(|root| {
            GoModuleBoundaries::owns_normalized_project(norm, nearest.as_deref(), root)
        })
    }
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
    let listed = go_work.and_then(|go_work| go_work.as_ref().ok());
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
