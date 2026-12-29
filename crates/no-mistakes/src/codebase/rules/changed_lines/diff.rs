use super::ChangedLines;
use anyhow::Result;
use git2::{Delta, Diff, DiffFindOptions, DiffOptions, Repository, Tree};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn build_diff<'repo>(
    repo: &'repo Repository,
    canonical_workdir: &Path,
    merge_base: &Tree<'repo>,
    head_tree: Option<&Tree<'repo>>,
    selected: &BTreeSet<PathBuf>,
    ignore_whitespace_eol: bool,
) -> Result<Option<Diff<'repo>>> {
    let candidates = match head_tree {
        Some(head_tree) => {
            super::candidates::collect_tree_candidate_paths(repo, merge_base, head_tree, selected)?
        }
        None => super::candidates::collect_candidate_paths(
            repo,
            canonical_workdir,
            merge_base,
            selected,
        )?,
    };
    if candidates.diff_paths.is_empty() {
        return Ok(None);
    }
    if let Some(observer) = crate::diagnostics::current() {
        observer.increment(
            "changed_lines.diff_paths",
            candidates.diff_paths.len() as u64,
        );
    }

    let mut options = diff_options(ignore_whitespace_eol, head_tree.is_none());
    for path in &candidates.diff_paths {
        options.pathspec(path)?;
    }
    let mut diff = match head_tree {
        Some(head_tree) => {
            repo.diff_tree_to_tree(Some(merge_base), Some(head_tree), Some(&mut options))?
        }
        None => repo.diff_tree_to_workdir(Some(merge_base), Some(&mut options))?,
    };
    if candidates.has_added_in_selected
        && diff.deltas().any(|delta| delta.status() == Delta::Deleted)
    {
        let mut find_opts = DiffFindOptions::new();
        find_opts.renames(true);
        if head_tree.is_none() {
            find_opts.for_untracked(true);
        }
        diff.find_similar(Some(&mut find_opts))?;
    }
    Ok(Some(diff))
}

pub(super) fn collect_changed_lines(
    diff: &Diff<'_>,
    selected: &BTreeSet<PathBuf>,
    prefix: &Path,
) -> Result<BTreeMap<String, ChangedLines>> {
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
                let file = no_mistakes_invocation::platform::path::os_path_to_slash_string(path);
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

fn diff_options(ignore_whitespace_eol: bool, include_untracked: bool) -> DiffOptions {
    let mut options = DiffOptions::new();
    options
        .disable_pathspec_match(true)
        .context_lines(0)
        .ignore_whitespace_eol(ignore_whitespace_eol);
    if include_untracked {
        options
            .include_untracked(true)
            .recurse_untracked_dirs(true)
            .show_untracked_content(true);
    }
    options
}
