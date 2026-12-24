fn shares_batch_ignore_scope(
    master_root: &std::path::Path,
    report_root: &std::path::Path,
    master_snapshot: &no_mistakes::codebase::ts_source::VisiblePathSnapshot,
) -> bool {
    if report_root == master_root {
        return true;
    }
    if !report_root.starts_with(master_root) {
        return false;
    }
    if master_snapshot.git_index_available_for(master_root) {
        return true;
    }
    if !master_snapshot.has_visited_dir(report_root) {
        return false;
    }
    // Standalone non-Git discovery sets `parents(false)`, so ignore files on
    // ancestors between `master_root` and `report_root` do not apply to a
    // report rooted at `report_root`.
    report_root
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(master_root))
        .all(|dir| !has_local_ignore_file(dir))
}

fn has_local_ignore_file(dir: &std::path::Path) -> bool {
    no_mistakes_invocation::RepoPath::resolve_os_path(dir, ".gitignore").exists()
        || no_mistakes_invocation::RepoPath::resolve_os_path(dir, ".ignore").exists()
}
