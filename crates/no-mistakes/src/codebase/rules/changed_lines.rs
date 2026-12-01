use crate::codebase::ts_source::SourceStore;
use anyhow::{Context, Result};
use git2::{Delta, DiffFindOptions, DiffOptions, Repository};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Default)]
pub(super) struct ChangedLines {
    pub(super) added: BTreeSet<u32>,
    pub(super) deletion_anchors: BTreeSet<u32>,
}

pub(super) fn changed_lines(
    root: &Path,
    base: &str,
    paths: &[PathBuf],
    label: &str,
) -> Result<BTreeMap<String, ChangedLines>> {
    if paths.is_empty() {
        return Ok(BTreeMap::new());
    }
    let selected = selected_keys(root, paths, label)?;
    Ok(filter(diff_tree(root, base, label)?, &selected))
}

/// Same result as `changed_lines`, with the whole-tree diff computed once per
/// request and shared by every caller through the source store.
pub(super) fn changed_lines_shared(
    sources: &SourceStore,
    root: &Path,
    base: &str,
    paths: &[PathBuf],
    label: &str,
) -> Result<BTreeMap<String, ChangedLines>> {
    if paths.is_empty() {
        return Ok(BTreeMap::new());
    }
    let selected = selected_keys(root, paths, label)?;
    let key = format!("changed-lines\0{}\0{base}", root.display());
    let all = sources.memoized_ok(&key, || diff_tree(root, base, label))?;
    Ok(filter(all.as_ref().clone(), &selected))
}

fn selected_keys(root: &Path, paths: &[PathBuf], label: &str) -> Result<BTreeSet<String>> {
    paths
        .iter()
        .map(|path| {
            let relative = path
                .strip_prefix(root)
                .with_context(|| format!("{label} diff target is outside its root"))?;
            Ok(relative
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/"))
        })
        .collect()
}

fn filter(
    mut all: BTreeMap<String, ChangedLines>,
    selected: &BTreeSet<String>,
) -> BTreeMap<String, ChangedLines> {
    all.retain(|file, _| selected.contains(file));
    all
}

fn diff_tree(root: &Path, base: &str, label: &str) -> Result<BTreeMap<String, ChangedLines>> {
    let repo = Repository::discover(root)
        .with_context(|| format!("open repository for {label} diff scope"))?;
    let workdir = repo
        .workdir()
        .with_context(|| format!("{label} diff scope requires a Git worktree"))?;
    let canonical_workdir = workdir.canonicalize()?;
    let canonical_root = root.canonicalize()?;
    let prefix = canonical_root
        .strip_prefix(&canonical_workdir)
        .with_context(|| format!("{label} diff root is outside the Git worktree"))?;
    let base = repo
        .revparse_single(base)
        .with_context(|| format!("resolve {label} diff base"))?
        .peel_to_commit()?;
    let head = repo.head()?.peel_to_commit()?;
    let merge_base = repo
        .find_commit(repo.merge_base(base.id(), head.id())?)?
        .tree()?;
    let mut options = diff_options();
    let mut diff = repo.diff_tree_to_workdir(Some(&merge_base), Some(&mut options))?;
    diff.find_similar(Some(
        DiffFindOptions::new().renames(true).for_untracked(true),
    ))?;
    let mut changed: BTreeMap<String, ChangedLines> = BTreeMap::new();
    diff.foreach(
        &mut |_, _| true,
        None,
        None,
        Some(&mut |delta, hunk, line| {
            let position = match (line.origin(), hunk) {
                ('+', _) => line.new_lineno().map(|number| (number, false)),
                ('-', Some(hunk)) if delta.status() != Delta::Deleted && hunk.new_lines() == 0 => {
                    // A deletion-only hunk is anchored at its preceding surviving line.
                    Some((hunk.new_start(), true))
                }
                _ => None,
            };
            let path = delta
                .new_file()
                .path()
                .and_then(|path| path.strip_prefix(prefix).ok());
            if let (Some(path), Some((number, deletion))) = (path, position) {
                let file = path
                    .to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/");
                let lines = changed.entry(file).or_default();
                if deletion {
                    lines.deletion_anchors.insert(number);
                } else {
                    lines.added.insert(number);
                }
            }
            true
        }),
    )?;
    Ok(changed)
}

fn diff_options() -> DiffOptions {
    let mut options = DiffOptions::new();
    options
        .disable_pathspec_match(true)
        .context_lines(0)
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .show_untracked_content(true);
    options
}

#[cfg(test)]
mod tests;
