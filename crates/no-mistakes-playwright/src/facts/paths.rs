use anyhow::Result;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use std::path::Path;

pub fn build_globset(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = GlobBuilder::new(pattern).literal_separator(false).build()?;
        builder.add(glob);
    }
    Ok(builder.build()?)
}

/// Only a single path segment can match a single star in a Playwright pattern.
pub fn proof_globs(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(GlobBuilder::new(pattern).literal_separator(true).build()?);
    }
    Ok(builder.build()?)
}

pub fn relative_string(root: &Path, path: &Path) -> String {
    no_mistakes_invocation::RepoPath::relative_os_display(root, path)
}

pub fn slash_path(path: &Path) -> String {
    no_mistakes_invocation::RepoPath::slash_os_display(path)
}
