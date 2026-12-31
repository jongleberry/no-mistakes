use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, PathSet};
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(super) fn read_go_work_uses(
    root: &Path,
    go_work: Option<&Result<BTreeSet<RepoPath>, String>>,
) -> (PathSet, bool) {
    let mut uses = PathSet::default();
    let mut unreadable = false;
    match go_work {
        Some(Ok(entries)) => {
            for entry in entries {
                uses.insert(normalize_path(&RepoPath::resolve_os_path(
                    root,
                    entry.display_or_dot(),
                )));
            }
        }
        Some(Err(_)) => unreadable = true,
        None => {}
    }
    (uses, unreadable)
}

pub(super) fn read_root_go_work(
    root: &Path,
    visible_paths: &[PathBuf],
    sources: &SourceStore,
) -> Option<Result<BTreeSet<RepoPath>, String>> {
    let has_go_mod = visible_paths
        .iter()
        .any(|file| file.file_name().is_some_and(|name| name == "go.mod"));
    if !has_go_mod {
        return None;
    }
    let path = RepoPath::resolve_os_path(root, "go.work");
    match sources.read_path(&path) {
        Ok(text) => {
            Some(crate::config::v2::go_work_modules(&text).map_err(|error| format!("{error:#}")))
        }
        Err(error) => (error.kind() != ErrorKind::NotFound).then(|| Err(error.to_string())),
    }
}

pub(super) fn collect_parent_replaces(
    norm_root: &Path,
    configured_roots: &PathSet,
    manifests: &PathSet,
    sources: Option<&SourceStore>,
) -> (FxHashMap<PathBuf, PathSet>, PathSet) {
    let mut replaces: FxHashMap<PathBuf, PathSet> = fx_map();
    let mut unreadable = PathSet::default();
    let Some(sources) = sources else {
        return (replaces, unreadable);
    };
    for parent in configured_roots {
        let Some(manifest_dir) = parent
            .ancestors()
            .take_while(|dir| dir.starts_with(norm_root))
            .find(|dir| manifests.contains(*dir))
        else {
            continue;
        };
        let manifest_path = manifest_dir.join("go.mod");
        match sources.read_path(&manifest_path) {
            Ok(text) => {
                if let Some(targets) =
                    no_mistakes_lockfile::lockfile::parse_gomod_local_replaces(&text)
                {
                    let entry = replaces.entry(parent.clone()).or_default();
                    for target in targets {
                        entry.insert(normalize_path(&crate::config::resolve(
                            manifest_dir,
                            Path::new(&target),
                        )));
                    }
                } else {
                    unreadable.insert(parent.clone());
                }
            }
            Err(error) => {
                if error.kind() != ErrorKind::NotFound {
                    unreadable.insert(parent.clone());
                }
            }
        }
    }
    (replaces, unreadable)
}
