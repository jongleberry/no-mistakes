//! Tells a deleted file from a path that never existed.
//!
//! Both are missing on disk. Git still lists a deleted file in its index, in
//! `HEAD` or in the base of the change; `classify_missing_paths` also checks
//! `git log --diff-filter=D` for files deleted in earlier commits, and falls
//! back to a neutral warning when Git history is shallow or unreadable. Git
//! runs only for paths that are missing, so a query for files that exist costs
//! nothing extra.

use anyhow::Result;
use git::{git_deleted_earlier, git_history_state, git_listed, GitHistoryState};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

mod git;

/// Keeps each command line well below the operating system's length limit.
const PATHS_PER_COMMAND: usize = 500;

/// The warning for a changed file or a missing path when Git history cannot
/// distinguish an earlier deletion from a typo.
#[doc(hidden)]
pub const UNKNOWN_CHANGED_FILE: &str =
    "not on disk and not known to Git: deleted earlier or misspelled";

/// The warning for a query file that Git deleted in an earlier commit.
#[doc(hidden)]
pub const DELETED_EARLIER_FILE: &str = "not on disk; deleted in an earlier commit";

#[doc(hidden)]
pub struct MissingPathClassification {
    #[doc(hidden)]
    pub warned: HashMap<PathBuf, &'static str>,
    #[doc(hidden)]
    pub unknown: HashSet<PathBuf>,
}

/// Splits missing paths into warned paths (deleted earlier, or unreadable/shallow
/// Git history) and paths Git never knew.
#[doc(hidden)]
pub fn classify_missing_paths(
    root: &Path,
    paths: impl IntoIterator<Item = PathBuf>,
    base: Option<&str>,
) -> Result<MissingPathClassification> {
    let mut unknown = unknown_paths(root, paths, base)?;
    let mut warned = HashMap::new();
    for (directory, relative) in by_directory(root, &unknown) {
        match git_history_state(&directory)? {
            GitHistoryState::OutsideRepo => continue,
            GitHistoryState::Incomplete => {
                warn_all(&directory, &relative, &mut unknown, &mut warned);
            }
            GitHistoryState::Complete => {
                for chunk in relative.chunks(PATHS_PER_COMMAND) {
                    let Some(listed_paths) = git_deleted_earlier(&directory, chunk)? else {
                        warn_all(&directory, chunk, &mut unknown, &mut warned);
                        continue;
                    };
                    for listed in listed_paths {
                        for known in listed.ancestors() {
                            let candidate = directory.join(known);
                            if unknown.remove(&candidate) {
                                warned.insert(candidate, DELETED_EARLIER_FILE);
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(MissingPathClassification { warned, unknown })
}

fn warn_all(
    directory: &Path,
    relative: &[PathBuf],
    unknown: &mut HashSet<PathBuf>,
    warned: &mut HashMap<PathBuf, &'static str>,
) {
    for rel in relative {
        let candidate = directory.join(rel);
        if unknown.remove(&candidate) {
            warned.insert(candidate, UNKNOWN_CHANGED_FILE);
        }
    }
}

/// The absolute `paths` that are neither on disk nor known to Git. Outside a
/// Git repository only the disk can answer.
#[doc(hidden)]
pub fn unknown_paths(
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
#[doc(hidden)]
pub fn not_a_file(path: &Path) -> anyhow::Error {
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
