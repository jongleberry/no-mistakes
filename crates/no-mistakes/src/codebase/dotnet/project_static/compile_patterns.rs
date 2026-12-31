use super::resolve_msbuild_path;
use no_mistakes_invocation::platform::path::is_windows_host;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

// MSBuild uses * and ? as wildcards. Other globset syntax, including
// brackets in directory names, is literal. Match only the prepared inventory.
pub(super) fn expand(directory: &Path, value: &str, files: &[PathBuf]) -> Vec<PathBuf> {
    let path = resolve_msbuild_path(directory, value);
    expand_path(path, files)
}

pub(super) fn expand_path(path: PathBuf, files: &[PathBuf]) -> Vec<PathBuf> {
    matches(path, files, is_windows_host())
}

fn matches(path: PathBuf, files: &[PathBuf], ignore_case: bool) -> Vec<PathBuf> {
    let pattern = RepoPath::slash_os_display(&path);
    if !pattern.contains(['*', '?']) {
        return vec![path];
    }
    let Ok(glob) = pattern_glob(&pattern, ignore_case) else {
        return Vec::new();
    };
    let matcher = glob.compile_matcher();
    files
        .iter()
        .filter(|file| matcher.is_match(file))
        .cloned()
        .collect()
}

pub(super) fn pattern_glob(
    pattern: &str,
    ignore_case: bool,
) -> Result<globset::Glob, globset::Error> {
    let pattern = globset::escape(pattern)
        .replace("[*]", "*")
        .replace("[?]", "?");
    globset::GlobBuilder::new(&pattern)
        .case_insensitive(ignore_case)
        .literal_separator(true)
        .backslash_escape(false)
        .build()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
