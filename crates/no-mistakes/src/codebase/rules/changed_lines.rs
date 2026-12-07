use crate::codebase::analysis_session::{AnalysisSession, ChangedLinesKey};
use anyhow::{Context, Result};
use git2::{Repository, Tree};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod candidates;
mod diff;

#[derive(Clone, Default)]
pub(crate) struct ChangedLines {
    pub(super) added: BTreeSet<u32>,
    pub(super) deletion_anchors: BTreeSet<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChangedLinesSpec<'a> {
    pub(crate) base: &'a str,
    pub(crate) head: Option<&'a str>,
    pub(crate) ignore_whitespace_eol: bool,
}

impl<'a> ChangedLinesSpec<'a> {
    pub(crate) const fn worktree(base: &'a str) -> Self {
        Self {
            base,
            head: None,
            ignore_whitespace_eol: false,
        }
    }
}

pub(super) fn changed_lines_cached(
    session: Option<&AnalysisSession>,
    root: &Path,
    spec: ChangedLinesSpec<'_>,
    paths: &[PathBuf],
    label: &str,
) -> Result<Arc<BTreeMap<String, ChangedLines>>> {
    if let Some(session) = session {
        let key = ChangedLinesKey::new(
            root,
            spec.base,
            spec.head,
            spec.ignore_whitespace_eol,
            paths,
        );
        if let Some(cached) = session.cached_changed_lines(&key) {
            return Ok(cached);
        }
        let computed = Arc::new(changed_lines(root, spec, paths, label)?);
        session.store_changed_lines(key, Arc::clone(&computed));
        return Ok(computed);
    }
    Ok(Arc::new(changed_lines(root, spec, paths, label)?))
}

pub(super) fn changed_lines(
    root: &Path,
    spec: ChangedLinesSpec<'_>,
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
    let (merge_base, head_tree) = resolve_diff_trees(&repo, spec, label)?;
    let mut selected = BTreeSet::new();
    for path in paths {
        let relative = path
            .strip_prefix(root)
            .with_context(|| format!("{label} diff target is outside its root"))?;
        selected.insert(prefix.join(relative));
    }

    let Some(diff) = diff::build_diff(
        &repo,
        &canonical_workdir,
        &merge_base,
        head_tree.as_ref(),
        &selected,
        spec.ignore_whitespace_eol,
    )?
    else {
        return Ok(BTreeMap::new());
    };
    diff::collect_changed_lines(&diff, &selected, prefix)
}

fn resolve_diff_trees<'repo>(
    repo: &'repo Repository,
    spec: ChangedLinesSpec<'_>,
    label: &str,
) -> Result<(Tree<'repo>, Option<Tree<'repo>>)> {
    let base = repo
        .revparse_single(spec.base)
        .with_context(|| format!("resolve {label} diff base"))?
        .peel_to_commit()?;
    let head = match spec.head {
        Some(head) => repo
            .revparse_single(head)
            .with_context(|| format!("resolve {label} diff head"))?
            .peel_to_commit()?,
        None => repo.head()?.peel_to_commit()?,
    };
    let merge_base = repo
        .find_commit(repo.merge_base(base.id(), head.id())?)?
        .tree()?;
    let head_tree = spec.head.is_some().then(|| head.tree()).transpose()?;
    Ok((merge_base, head_tree))
}

#[cfg(test)]
mod tests;
