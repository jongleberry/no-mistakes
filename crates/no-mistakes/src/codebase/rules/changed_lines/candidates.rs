use anyhow::Result;
use git2::{Delta, DiffDelta, DiffOptions, Index, Repository, Tree};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) struct CandidatePaths {
    pub(super) diff_paths: BTreeSet<PathBuf>,
    pub(super) has_added_in_selected: bool,
}

pub(super) fn collect_candidate_paths(
    repo: &Repository,
    canonical_workdir: &Path,
    merge_base: &Tree<'_>,
    selected: &BTreeSet<PathBuf>,
) -> Result<CandidatePaths> {
    let index = repo.index()?;
    let mut tree_index_opts = DiffOptions::new();
    tree_index_opts.disable_pathspec_match(true);
    let tree_to_index =
        repo.diff_tree_to_index(Some(merge_base), Some(&index), Some(&mut tree_index_opts))?;

    let mut selected_candidates = BTreeSet::new();
    let mut deleted_candidates = BTreeSet::new();
    let mut has_added_in_selected = false;

    for delta in tree_to_index.deltas() {
        record_delta(
            &delta,
            selected,
            &mut selected_candidates,
            &mut deleted_candidates,
            &mut has_added_in_selected,
        );
    }

    let mut workdir_opts = DiffOptions::new();
    workdir_opts
        .disable_pathspec_match(true)
        .include_untracked(true)
        .recurse_untracked_dirs(true);
    for path in selected {
        workdir_opts.pathspec(path)?;
    }
    let index_to_workdir = repo.diff_index_to_workdir(Some(&index), Some(&mut workdir_opts))?;
    for delta in index_to_workdir.deltas() {
        record_delta(
            &delta,
            selected,
            &mut selected_candidates,
            &mut deleted_candidates,
            &mut has_added_in_selected,
        );
    }

    if selected_candidates.is_empty() {
        return Ok(CandidatePaths {
            diff_paths: BTreeSet::new(),
            has_added_in_selected: false,
        });
    }

    let mut diff_paths = selected_candidates;
    if has_added_in_selected {
        diff_paths.extend(deleted_candidates);
        diff_paths.extend(unstaged_deleted_paths(
            canonical_workdir,
            &index,
            &diff_paths,
        ));
    }

    Ok(CandidatePaths {
        diff_paths,
        has_added_in_selected,
    })
}

pub(super) fn collect_tree_candidate_paths(
    repo: &Repository,
    merge_base: &Tree<'_>,
    head_tree: &Tree<'_>,
    selected: &BTreeSet<PathBuf>,
) -> Result<CandidatePaths> {
    let mut tree_opts = DiffOptions::new();
    tree_opts.disable_pathspec_match(true);
    let tree_diff = repo.diff_tree_to_tree(Some(merge_base), Some(head_tree), Some(&mut tree_opts))?;

    let mut selected_candidates = BTreeSet::new();
    let mut deleted_candidates = BTreeSet::new();
    let mut has_added_in_selected = false;

    for delta in tree_diff.deltas() {
        record_delta(
            &delta,
            selected,
            &mut selected_candidates,
            &mut deleted_candidates,
            &mut has_added_in_selected,
        );
    }

    if selected_candidates.is_empty() {
        return Ok(CandidatePaths {
            diff_paths: BTreeSet::new(),
            has_added_in_selected: false,
        });
    }

    let mut diff_paths = selected_candidates;
    if has_added_in_selected {
        diff_paths.extend(deleted_candidates);
    }

    Ok(CandidatePaths {
        diff_paths,
        has_added_in_selected,
    })
}

fn record_delta(
    delta: &DiffDelta<'_>,
    selected: &BTreeSet<PathBuf>,
    selected_candidates: &mut BTreeSet<PathBuf>,
    deleted_candidates: &mut BTreeSet<PathBuf>,
    has_added_in_selected: &mut bool,
) {
    let status = delta.status();
    if let Some(old_path) = delta.old_file().path() {
        if selected.contains(old_path) {
            selected_candidates.insert(old_path.to_path_buf());
        }
        if status == Delta::Deleted {
            deleted_candidates.insert(old_path.to_path_buf());
        }
    }
    if let Some(new_path) = delta.new_file().path() {
        if selected.contains(new_path) {
            selected_candidates.insert(new_path.to_path_buf());
            if matches!(status, Delta::Added | Delta::Untracked) {
                *has_added_in_selected = true;
            }
        }
    }
}

fn unstaged_deleted_paths(
    canonical_workdir: &Path,
    index: &Index,
    already_known: &BTreeSet<PathBuf>,
) -> Vec<PathBuf> {
    const GITLINK_MODE: u32 = 0o160000;
    const FILE_TYPE_MASK: u32 = 0o170000;
    let tracked: Vec<PathBuf> = index
        .iter()
        .filter(|entry| (entry.mode & FILE_TYPE_MASK) != GITLINK_MODE)
        .filter_map(|entry| {
            no_mistakes_invocation::platform::path::path_from_os_bytes_strict(&entry.path)
        })
        .filter(|path| !already_known.contains(path))
        .collect();
    tracked
        .into_par_iter()
        .filter(|rel| {
            std::fs::symlink_metadata(canonical_workdir.join(rel))
                .map_or(true, |meta| meta.is_dir())
        })
        .collect()
}
