use super::LOCKFILE_BASENAMES;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn detect_lockfiles_at_refs(
    git_root: &Path,
    root: &Path,
    base: &str,
    head: &str,
) -> io::Result<Vec<PathBuf>> {
    let mut lockfiles = Vec::new();
    for name in LOCKFILE_BASENAMES {
        let path = no_mistakes_invocation::RepoPath::resolve_os_path(root, name);
        let rel = git_lockfile_path(git_root, &path);
        if git_path_exists(git_root, head, &rel)? || git_path_exists(git_root, base, &rel)? {
            lockfiles.push(path);
        }
    }
    Ok(lockfiles)
}

/// Includes visible worktree lockfiles and base-tracked lockfiles missing from disk.
pub fn detect_worktree_lockfiles(
    git_root: &Path,
    root: &Path,
    base: &str,
    is_visible: impl Fn(&Path) -> bool,
) -> io::Result<Vec<PathBuf>> {
    let candidates: Vec<_> = LOCKFILE_BASENAMES
        .iter()
        .map(|name| {
            let path = no_mistakes_invocation::RepoPath::resolve_os_path(root, name);
            let visible = is_visible(&path);
            let missing = !visible
                && std::fs::symlink_metadata(&path)
                    .is_err_and(|error| error.kind() == io::ErrorKind::NotFound);
            let rel = missing.then(|| git_lockfile_path(git_root, &path));
            (path, visible, rel)
        })
        .collect();
    let missing: Vec<_> = candidates
        .iter()
        .filter_map(|(_, _, relative)| relative.as_deref())
        .collect();
    let tracked = base_lockfile_paths(git_root, base, &missing)?;
    let tracked: std::collections::HashSet<_> = tracked.split(|byte| *byte == 0).collect();
    Ok(candidates
        .into_iter()
        .filter(|(_, visible, relative)| {
            *visible
                || relative
                    .as_ref()
                    .is_some_and(|path| tracked.contains(path.as_bytes()))
        })
        .map(|(path, _, _)| path)
        .collect())
}

fn base_lockfile_paths(git_root: &Path, base: &str, paths: &[&str]) -> io::Result<Vec<u8>> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let mut command = Command::new("git");
    command
        .args([
            "--literal-pathspecs",
            "ls-tree",
            "--full-tree",
            "--name-only",
            "-z",
            "--end-of-options",
            base,
            "--",
        ])
        .args(paths)
        .current_dir(git_root);
    let output = no_mistakes_invocation::command_output(&mut command)?;
    if output.status.success() {
        Ok(output.stdout)
    } else if git_ref_exists(git_root, &format!("{base}^{{tree}}"))? {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "could not list lockfiles at ref `{base}`: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ))
    } else {
        Ok(Vec::new())
    }
}

pub fn git_lockfile_path(root: &Path, path: &Path) -> String {
    no_mistakes_invocation::platform::path::os_path_to_slash_string(
        path.strip_prefix(root).unwrap_or(path),
    )
}

pub fn git_show_file(root: &Path, reference: &str, rel: &str) -> io::Result<Option<String>> {
    let mut command = Command::new("git");
    command
        .args(["cat-file", "blob", &format!("{reference}:{rel}")])
        .current_dir(root);
    let output = no_mistakes_invocation::command_output(&mut command)?;
    if output.status.success() {
        String::from_utf8(output.stdout).map(Some).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("`{rel}` at ref `{reference}` is not valid UTF-8: {error}"),
            )
        })
    } else if git_path_exists(root, reference, rel)? {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("`{rel}` at ref `{reference}` could not be read as a file"),
        ))
    } else {
        Ok(None)
    }
}

fn git_path_exists(root: &Path, reference: &str, rel: &str) -> io::Result<bool> {
    let mut command = Command::new("git");
    command
        .args([
            "--literal-pathspecs",
            "ls-tree",
            "--full-tree",
            "-z",
            reference,
            "--",
            rel,
        ])
        .current_dir(root);
    let output = no_mistakes_invocation::command_output(&mut command)?;
    if output.status.success() {
        return Ok(!output.stdout.is_empty());
    }
    if git_ref_exists(root, reference)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "could not list `{rel}` at ref `{reference}`: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ));
    }
    Ok(false)
}

pub fn git_ref_exists(root: &Path, reference: &str) -> io::Result<bool> {
    let mut command = Command::new("git");
    command
        .args(["rev-parse", "--verify", "--end-of-options", reference])
        .current_dir(root);
    Ok(no_mistakes_invocation::command_output(&mut command)?
        .status
        .success())
}
