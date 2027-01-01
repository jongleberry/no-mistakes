/// Build an ignore walker that keeps gitignore semantics without leaking
/// ignore files from outside the nearest git root.
///
/// `require_git(false)` is required for ad-hoc directories that have a
/// `.gitignore` but no `.git` metadata. Combined with default `parents(true)`,
/// that also reads `.gitignore` files *above* a git worktree. Cursor worktrees
/// live under `~/.cursor/worktrees`, whose parent `.gitignore` is `*`, so every
/// fallback walk would return no files. A worktree pointer or a Git directory
/// with HEAD enables parent matching up to the checkout boundary. A leftover
/// directory without HEAD must not expose ad-hoc roots to ancestor ignores.
pub fn ignore_walk_builder(root: &Path) -> WalkBuilder {
    let mut builder = WalkBuilder::new(root);
    if has_git_metadata(root) {
        builder.require_git(true);
    } else {
        builder.require_git(false).parents(false);
    }
    builder
}

fn has_git_metadata(start: &Path) -> bool {
    start.ancestors().any(|dir| {
        let git = dir.join(".git");
        git.metadata()
            .is_ok_and(|metadata| metadata.is_file() || git.join("HEAD").is_file())
    })
}
