use anyhow::{ensure, Context, Result};
use git2::{FileMode, Oid, Repository};
use std::path::Path;
use std::sync::Arc;

/// Read committed blob bytes from an explicit Git revision without touching the worktree.
pub struct HeadTree {
    repo: Repository,
    tree_id: Oid,
    prefix_slash: String,
    head: String,
}

impl HeadTree {
    pub fn open(root: &Path, head: &str) -> Result<Self> {
        let repo =
            Repository::discover(root).with_context(|| format!("open repository for `{head}`"))?;
        let workdir = repo
            .workdir()
            .with_context(|| format!("revision `{head}` requires a Git worktree"))?;
        let prefix = root
            .canonicalize()?
            .strip_prefix(workdir.canonicalize()?)
            .with_context(|| format!("root is outside the Git worktree for `{head}`"))?
            .to_path_buf();
        let prefix_slash = no_mistakes_invocation::platform::path::os_path_to_slash_string(&prefix);
        let tree_id = repo
            .revparse_single(head)
            .with_context(|| format!("resolve revision `{head}`"))?
            .peel_to_commit()
            .with_context(|| format!("peel revision `{head}` to commit"))?
            .tree_id();
        Ok(Self {
            repo,
            tree_id,
            prefix_slash,
            head: head.to_owned(),
        })
    }

    pub fn read_utf8(&self, relative_file: &str) -> Result<Arc<str>> {
        let tree_path = if self.prefix_slash.is_empty() {
            relative_file.to_owned()
        } else {
            format!("{}/{relative_file}", self.prefix_slash)
        };
        let tree = self.repo.find_tree(self.tree_id)?;
        let entry = tree
            .get_path(Path::new(&tree_path))
            .with_context(|| format!("find `{tree_path}` at revision `{}`", self.head))?;
        let mode = entry.filemode();
        ensure!(
            mode == i32::from(FileMode::Blob) || mode == i32::from(FileMode::BlobExecutable),
            "`{tree_path}` at revision `{}` is not a regular file",
            self.head
        );
        let blob = self.repo.find_blob(entry.id())?;
        let text = std::str::from_utf8(blob.content()).with_context(|| {
            format!("invalid UTF-8 in `{tree_path}` at revision `{}`", self.head)
        })?;
        Ok(Arc::from(text))
    }
}

#[cfg(test)]
#[path = "head_tree_tests.rs"]
mod tests;
