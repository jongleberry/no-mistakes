use anyhow::Result;
use no_mistakes_rule_kernel::{path_filter::GlobMatcher, paths::relative_slash_path};
use std::path::{Path, PathBuf};

pub fn filter_files(
    root: &Path,
    rule_id: &str,
    files: Vec<PathBuf>,
    include: &[String],
    exclude: &[String],
) -> Result<Vec<PathBuf>> {
    let include = GlobMatcher::new(include, &format!("{rule_id} include"))?;
    let exclude = GlobMatcher::new(exclude, &format!("{rule_id} exclude"))?;
    let files: Vec<PathBuf> = files
        .into_iter()
        .filter(|path| {
            let rel = relative_slash_path(root, path);
            (include.is_empty() || include.is_match(&rel))
                && (exclude.is_empty() || !exclude.is_match(&rel))
        })
        .collect();
    Ok(files)
}
