use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

pub(crate) fn publish(
    root: &Path,
    relative: &str,
    baseline: &impl Serialize,
    existing: bool,
) -> Result<Vec<u8>> {
    let mut content = serde_json::to_vec_pretty(baseline)?;
    content.push(b'\n');
    publish_bytes(root, relative, &content, existing)?;
    Ok(content)
}

pub(crate) fn publish_bytes(
    root: &Path,
    relative: &str,
    content: &[u8],
    existing: bool,
) -> Result<()> {
    let relative = Path::new(relative);
    ensure_outside_git_metadata(relative)?;
    let parent = crate::config::resolve(
        root,
        relative.parent().expect("baseline path was validated"),
    );
    crate::invocation::commit_timeout()?;
    let canonical_parent = prepare_parent(root, &parent)?;
    let output = canonical_parent.join(relative.file_name().expect("baseline path was validated"));
    if existing {
        let metadata = output
            .symlink_metadata()
            .context("inspect baseline before publication")?;
        ensure!(metadata.is_file(), "baselineFile must be a regular file");
    }
    let mut temporary = tempfile::NamedTempFile::new_in(&canonical_parent)?;
    temporary.write_all(content)?;
    crate::invocation::commit_timeout()?;
    if existing {
        temporary.persist(&output)
    } else {
        temporary.persist_noclobber(&output)
    }
    .map_err(|error| error.error)
    .context("publish baseline")?;
    Ok(())
}

pub(crate) fn staged_deletion(root: &Path, relative: &str) -> Result<bool> {
    let mut command = std::process::Command::new("git");
    command
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args([
            "--literal-pathspecs",
            "diff",
            "--cached",
            "--relative",
            "--no-renames",
            "--no-ext-diff",
            "--name-only",
            "--diff-filter=D",
            "-z",
            "--",
            relative,
        ]);
    let output = crate::invocation::command_output(&mut command)
        .context("compare the baseline path with Git HEAD")?;
    ensure!(
        output.status.success(),
        "compare the baseline path with Git HEAD: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(output
        .stdout
        .split(|&byte| byte == 0)
        .any(|path| path == relative.as_bytes()))
}

pub(crate) fn ensure_outside_git_metadata(relative: &Path) -> Result<()> {
    ensure!(
        !relative
            .components()
            .any(|component| { component.as_os_str().eq_ignore_ascii_case(".git") }),
        "baseline destination must be outside Git metadata"
    );
    Ok(())
}

pub(crate) fn resolved_destination(root: &Path, path: &Path) -> Result<PathBuf> {
    let canonical_root = root.canonicalize().context("resolve repository root")?;
    let mut suffix = Vec::new();
    let mut ancestor = path;
    loop {
        match ancestor.symlink_metadata() {
            Ok(_) => {
                let canonical = ancestor
                    .canonicalize()
                    .context("resolve baseline destination")?;
                ensure!(
                    canonical.starts_with(&canonical_root),
                    "baseline file must stay inside the repository"
                );
                let mut resolved = canonical;
                for part in suffix.iter().rev() {
                    resolved.push(part);
                }
                return Ok(resolved);
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                suffix.push(
                    ancestor
                        .file_name()
                        .context("resolve baseline destination")?
                        .to_os_string(),
                );
                ancestor = ancestor.parent().context("resolve baseline destination")?;
            }
            Err(error) => return Err(error).context("inspect baseline destination"),
        }
    }
}

fn prepare_parent(root: &Path, parent: &Path) -> Result<PathBuf> {
    let canonical_root = root.canonicalize().context("resolve repository root")?;
    let mut ancestor = parent;
    let canonical = loop {
        if ancestor == root {
            break canonical_root.clone();
        }
        match ancestor.canonicalize() {
            Ok(canonical) => break canonical,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                ancestor = ancestor
                    .parent()
                    .expect("baseline parent is within the root");
            }
            Err(error) => return Err(error).context("resolve baseline directory"),
        }
    };
    let relative = canonical
        .strip_prefix(&canonical_root)
        .context("baselineFile parent must stay inside the repository")?;
    ensure_outside_git_metadata(relative)?;
    if ancestor == parent {
        return Ok(canonical);
    }
    let directory = canonical.join(parent.strip_prefix(ancestor)?);
    fs::create_dir_all(&directory).context("create baseline directory")?;
    let directory = directory
        .canonicalize()
        .context("resolve baseline directory")?;
    let relative = directory
        .strip_prefix(&canonical_root)
        .context("baselineFile parent must stay inside the repository")?;
    ensure_outside_git_metadata(relative)?;
    Ok(directory)
}

pub(crate) fn check_path(root: &Path, path: &Path) -> Result<bool> {
    let root = root.canonicalize().context("resolve repository root")?;
    for ancestor in path.ancestors() {
        match ancestor.symlink_metadata() {
            Ok(metadata) => {
                ensure!(
                    ancestor.canonicalize()?.starts_with(&root),
                    "baseline file must stay inside the repository"
                );
                ensure!(
                    ancestor != path || metadata.is_file(),
                    "baselineFile must be a regular file"
                );
                return Ok(ancestor == path);
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error).context("inspect baseline path"),
        }
    }
    anyhow::bail!("could not resolve baseline path {}", path.display())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "baseline_file_io_tests.rs"]
mod tests;
