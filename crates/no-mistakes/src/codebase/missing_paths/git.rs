//! Git subprocess queries for missing-path classification.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

pub(super) enum GitHistoryState {
    Complete,
    Incomplete,
    OutsideRepo,
}

fn git_command(directory: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(directory)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    command
}

fn has_git_dir(directory: &Path) -> bool {
    directory.ancestors().any(|dir| {
        let git = dir.join(".git");
        let Ok(meta) = git.symlink_metadata() else {
            return false;
        };
        if meta.is_file() {
            return true;
        }
        meta.is_dir()
            && !matches!(
                git.join("HEAD").symlink_metadata(),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound
            )
    })
}

fn split_nul_paths(stdout: &[u8]) -> Vec<PathBuf> {
    stdout
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(no_mistakes_invocation::platform::path::path_from_os_bytes_lossy)
        .collect()
}

fn has_head(directory: &Path) -> Result<bool> {
    let mut command = git_command(directory);
    command.args(["rev-parse", "--verify", "-q", "HEAD"]);
    let output = match crate::invocation::command_output(&mut command) {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
            return Err(error).context("check whether Git repository has HEAD");
        }
        Err(_) => return Ok(false),
    };
    Ok(output.status.success())
}

/// Reports whether `directory` sits in a repository with complete history.
pub(super) fn git_history_state(directory: &Path) -> Result<GitHistoryState> {
    let mut command = git_command(directory);
    command.args(["rev-parse", "--is-shallow-repository"]);
    let output = match crate::invocation::command_output(&mut command) {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
            return Err(error).context("check whether Git repository is shallow");
        }
        Err(_) => {
            return Ok(if has_git_dir(directory) {
                GitHistoryState::Incomplete
            } else {
                GitHistoryState::OutsideRepo
            });
        }
    };
    if !output.status.success() {
        return Ok(if has_git_dir(directory) {
            GitHistoryState::Incomplete
        } else {
            GitHistoryState::OutsideRepo
        });
    }
    if std::str::from_utf8(&output.stdout).is_ok_and(|s| s.trim() == "true") {
        Ok(GitHistoryState::Incomplete)
    } else {
        Ok(GitHistoryState::Complete)
    }
}

/// The files at or below `paths` in the index, plus those of `tree` that the
/// index no longer has. Empty when Git cannot answer.
pub(super) fn git_listed(
    directory: &Path,
    paths: &[PathBuf],
    tree: Option<&str>,
) -> Result<Vec<PathBuf>> {
    let mut command = git_command(directory);
    command.args(["--literal-pathspecs", "ls-files", "-z", "--cached"]);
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
    Ok(split_nul_paths(&output.stdout))
}

/// Paths below `directory` that Git deleted in an earlier commit, or `None`
/// when Git cannot answer inside a repository with commits.
pub(super) fn git_deleted_earlier(
    directory: &Path,
    paths: &[PathBuf],
) -> Result<Option<Vec<PathBuf>>> {
    let mut command = git_command(directory);
    command
        .args([
            "--literal-pathspecs",
            "log",
            "--full-history",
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
        Err(_) => return Ok(None),
    };
    if !output.status.success() {
        return if !has_head(directory)? {
            Ok(Some(Vec::new()))
        } else {
            Ok(None)
        };
    }
    Ok(Some(split_nul_paths(&output.stdout)))
}
