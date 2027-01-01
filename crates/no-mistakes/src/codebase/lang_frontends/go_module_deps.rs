use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::GoWorkFile;
use crate::fx::PathSet;
use no_mistakes_invocation::RepoPath;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(super) struct GoWorkInfo {
    pub(super) uses: PathSet,
    pub(super) local_replaces: PathSet,
    pub(super) unreadable_go_work: bool,
    pub(super) unreadable_replace: bool,
}

pub(super) fn read_go_work_info(
    root: &Path,
    go_work: Option<&Result<GoWorkFile, String>>,
) -> GoWorkInfo {
    let mut info = GoWorkInfo {
        uses: PathSet::default(),
        local_replaces: PathSet::default(),
        unreadable_go_work: false,
        unreadable_replace: false,
    };
    match go_work {
        Some(Ok(file)) => {
            for entry in &file.uses {
                info.uses.insert(normalize_path(&RepoPath::resolve_os_path(
                    root,
                    entry.display_or_dot(),
                )));
            }
            for target in &file.local_replaces {
                info.local_replaces
                    .insert(normalize_path(&crate::config::resolve(
                        root,
                        Path::new(target),
                    )));
            }
            info.unreadable_replace = file.has_unreadable_replace;
        }
        Some(Err(_)) => info.unreadable_go_work = true,
        None => {}
    }
    info
}

pub(super) fn read_root_go_work(
    root: &Path,
    visible_paths: &[PathBuf],
    sources: &SourceStore,
) -> Option<Result<GoWorkFile, String>> {
    let has_go_mod = visible_paths
        .iter()
        .any(|file| file.file_name().is_some_and(|name| name == "go.mod"));
    if !has_go_mod {
        return None;
    }
    let path = RepoPath::resolve_os_path(root, "go.work");
    match sources.read_path(&path) {
        Ok(text) => {
            Some(crate::config::v2::go_work_file(&text).map_err(|error| format!("{error:#}")))
        }
        Err(error) => (error.kind() != ErrorKind::NotFound).then(|| Err(error.to_string())),
    }
}

pub(super) fn collect_local_replaces(
    norm_root: &Path,
    configured_roots: &PathSet,
    go_work_uses: &PathSet,
    manifests: &PathSet,
    sources: Option<&SourceStore>,
    mut local_replaces: PathSet,
    mut unreadable: bool,
) -> (PathSet, bool) {
    let Some(sources) = sources else {
        return (local_replaces, unreadable);
    };
    let mut manifest_dirs = PathSet::default();
    for configured in configured_roots {
        if let Some(manifest_dir) = configured
            .ancestors()
            .take_while(|dir| dir.starts_with(norm_root))
            .find(|dir| manifests.contains(*dir))
        {
            manifest_dirs.insert(manifest_dir.to_path_buf());
        }
    }
    for use_dir in go_work_uses {
        manifest_dirs.insert(use_dir.clone());
    }
    for manifest_dir in manifest_dirs {
        let manifest_path = manifest_dir.join("go.mod");
        match sources.read_path(&manifest_path) {
            Ok(text) => {
                if let Some(parsed) =
                    no_mistakes_lockfile::lockfile::parse_gomod_local_replaces(&text)
                {
                    if parsed.has_unreadable_replace {
                        unreadable = true;
                    }
                    for target in parsed.targets {
                        local_replaces.insert(normalize_path(&crate::config::resolve(
                            &manifest_dir,
                            Path::new(&target),
                        )));
                    }
                } else {
                    unreadable = true;
                }
            }
            Err(error) => {
                if error.kind() != ErrorKind::NotFound {
                    unreadable = true;
                }
            }
        }
    }
    (local_replaces, unreadable)
}
