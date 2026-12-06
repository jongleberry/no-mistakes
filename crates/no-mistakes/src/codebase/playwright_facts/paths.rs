use anyhow::Result;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use std::path::Path;

pub(crate) fn build_globset(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = GlobBuilder::new(pattern).literal_separator(false).build()?;
        builder.add(glob);
    }
    Ok(builder.build()?)
}

pub(crate) fn relative_string(root: &Path, path: &Path) -> String {
    no_mistakes_invocation::RepoPath::relative_os_display(root, path)
}

pub(crate) fn slash_path(path: &Path) -> String {
    no_mistakes_invocation::RepoPath::slash_os_display(path)
}
