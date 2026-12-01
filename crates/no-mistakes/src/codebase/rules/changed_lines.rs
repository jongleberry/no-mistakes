use crate::codebase::analysis_session::{AnalysisSession, ChangedLinesKey};
use anyhow::{Context, Result};
use git2::{Delta, DiffFindOptions, DiffOptions, Repository};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod candidates;

#[derive(Clone, Default)]
pub(crate) struct ChangedLines {
    pub(super) added: BTreeSet<u32>,
    pub(super) deletion_anchors: BTreeSet<u32>,
}

pub(super) fn changed_lines_cached(
    session: Option<&AnalysisSession>,
    root: &Path,
    base: &str,
    paths: &[PathBuf],
    label: &str,
) -> Result<Arc<BTreeMap<String, ChangedLines>>> {
    if let Some(session) = session {
        let key = ChangedLinesKey::new(root, base, paths);
        if let Some(cached) = session.cached_changed_lines(&key) {
            return Ok(cached);
        }
        let computed = Arc::new(changed_lines(root, base, paths, label)?);
        session.store_changed_lines(key, Arc::clone(&computed));
        return Ok(computed);
    }
    Ok(Arc::new(changed_lines(root, base, paths, label)?))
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
    if let Some(observer) = crate::diagnostics::current() {
        observer.increment("changed_lines.computations", 1);
    }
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
    let mut selected = BTreeSet::new();
    for path in paths {
        let relative = path
            .strip_prefix(root)
            .with_context(|| format!("{label} diff target is outside its root"))?;
        selected.insert(prefix.join(relative));
    }

    let candidates =
        candidates::collect_candidate_paths(&repo, &canonical_workdir, &merge_base, &selected)?;
    if candidates.diff_paths.is_empty() {
        return Ok(BTreeMap::new());
    }
    if let Some(observer) = crate::diagnostics::current() {
        observer.increment(
            "changed_lines.diff_paths",
            candidates.diff_paths.len() as u64,
        );
    }

    let mut options = diff_options();
    for path in &candidates.diff_paths {
        options.pathspec(path);
    }
    let mut diff = repo.diff_tree_to_workdir(Some(&merge_base), Some(&mut options))?;
    if candidates.has_added_in_selected
        && diff.deltas().any(|delta| delta.status() == Delta::Deleted)
    {
        diff.find_similar(Some(
            DiffFindOptions::new().renames(true).for_untracked(true),
        ))?;
    }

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
                .filter(|path| selected.contains(*path))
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
