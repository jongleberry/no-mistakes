//! Tells a deleted file from a path that never existed.
//!
//! Both are missing on disk. Git still lists a deleted file in its index, in
//! `HEAD` or in the base of the change. Git runs only for paths that are missing,
//! so a query for files that exist costs nothing extra.

use anyhow::{Context, Result};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Keeps each command line well below the operating system's length limit.
const PATHS_PER_COMMAND: usize = 500;

/// The warning for a changed file. Without the base of the change, a file that
/// an earlier commit deleted looks the same as a typo.
pub(crate) const UNKNOWN_CHANGED_FILE: &str =
    "not on disk and not known to Git: deleted earlier or misspelled";

/// The warning for a query file that Git deleted in an earlier commit.
pub(crate) const DELETED_EARLIER_FILE: &str = "not on disk; deleted in an earlier commit";

pub(crate) struct MissingPathClassification {
    pub(crate) deleted_earlier: HashSet<PathBuf>,
    pub(crate) unknown: HashSet<PathBuf>,
}

/// Splits missing paths into files deleted in an earlier commit and paths Git never knew.
pub(crate) fn classify_missing_paths(
    root: &Path,
    paths: impl IntoIterator<Item = PathBuf>,
    base: Option<&str>,
) -> Result<MissingPathClassification> {
    let mut unknown = unknown_paths(root, paths, base)?;
    let mut deleted_earlier = HashSet::new();
    for (directory, relative) in by_directory(root, &unknown) {
        for chunk in relative.chunks(PATHS_PER_COMMAND) {
            for listed in git_deleted_earlier(&directory, chunk)? {
                for known in listed.ancestors() {
                    let candidate = directory.join(known);
                    if unknown.remove(&candidate) {
                        deleted_earlier.insert(candidate);
                    }
                }
            }
        }
    }
    Ok(MissingPathClassification {
        deleted_earlier,
        unknown,
    })
}

/// The absolute `paths` that are neither on disk nor known to Git. Outside a
/// Git repository only the disk can answer.
pub(crate) fn unknown_paths(
    root: &Path,
    paths: impl IntoIterator<Item = PathBuf>,
    base: Option<&str>,
) -> Result<HashSet<PathBuf>> {
    let mut unknown: HashSet<PathBuf> = paths
        .into_iter()
        .filter(|path| path.symlink_metadata().is_err())
        .collect();
    for tree in [None, Some("HEAD"), base.filter(|base| !base.is_empty())] {
        for (directory, relative) in by_directory(root, &unknown) {
            for chunk in relative.chunks(PATHS_PER_COMMAND) {
                for listed in git_listed(&directory, chunk, tree)? {
                    // Git lists the files below a deleted directory.
                    for known in listed.ancestors() {
                        unknown.remove(&directory.join(known));
                    }
                }
            }
        }
    }
    Ok(unknown)
}

/// The error of a query for a file that does not exist.
pub(crate) fn not_a_file(path: &Path) -> anyhow::Error {
    anyhow::anyhow!("not a file: {}", path.display())
}

/// Groups `paths` by a directory that Git can run in: `root`, or the closest
/// existing parent of a path outside it.
fn by_directory(root: &Path, paths: &HashSet<PathBuf>) -> BTreeMap<PathBuf, Vec<PathBuf>> {
    let mut groups: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    for path in paths {
        let directory = if path.starts_with(root) {
            Some(root)
        } else {
            path.ancestors().skip(1).find(|parent| parent.is_dir())
        };
        let relative = directory.and_then(|directory| {
            let relative = path.strip_prefix(directory).ok()?;
            (!relative.as_os_str().is_empty()).then_some((directory, relative))
        });
        if let Some((directory, relative)) = relative {
            let group = groups.entry(directory.to_path_buf()).or_default();
            group.push(relative.to_path_buf());
        }
    }
    groups
}

/// The files at or below `paths` in the index, plus those of `tree` that the
/// index no longer has. Empty when Git cannot answer.
fn git_listed(directory: &Path, paths: &[PathBuf], tree: Option<&str>) -> Result<Vec<PathBuf>> {
    let mut command = Command::new("git");
    command
        .current_dir(directory)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args(["--literal-pathspecs", "ls-files", "-z", "--cached"]);
    if let Some(tree) = tree {
        command.arg(format!("--with-tree={tree}"));
    }
    command.arg("--").args(paths);
    let output = match crate::invocation::command_output(&mut command) {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
            return Err(error).context("ask Git for deleted files");
        }
        Err(_) => return Ok(Vec::new()),
    };
    if !output.status.success() {
        return Ok(Vec::new());
    }
    Ok(output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(no_mistakes_invocation::platform::path::path_from_os_bytes_lossy)
        .collect())
}

/// Paths below `directory` that Git deleted in an earlier commit.
fn git_deleted_earlier(directory: &Path, paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut command = Command::new("git");
    command
        .current_dir(directory)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args([
            "--literal-pathspecs",
            "log",
            "--relative",
            "--no-renames",
            "-m",
            "--diff-filter=D",
            "--format=",
            "--name-only",
            "-z",
            "--",
        ])
        .args(paths);
    let output = match crate::invocation::command_output(&mut command) {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
            return Err(error).context("ask Git for files deleted in earlier commits");
        }
        Err(_) => return Ok(Vec::new()),
    };
    if !output.status.success() {
        return Ok(Vec::new());
    }
    Ok(output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(no_mistakes_invocation::platform::path::path_from_os_bytes_lossy)
        .collect())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
