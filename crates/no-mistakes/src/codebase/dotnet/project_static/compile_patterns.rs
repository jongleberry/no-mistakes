use no_mistakes_invocation::RepoPath;
use std::path::PathBuf;

// MSBuild uses * and ? as wildcards. Other globset syntax, including
// brackets in directory names, is literal. Match only the prepared inventory.
pub(super) fn expand(path: PathBuf, files: &[PathBuf]) -> Vec<PathBuf> {
    let pattern = RepoPath::slash_os_display(&path);
    if !pattern.contains(['*', '?']) {
        return vec![path];
    }
    let pattern = globset::escape(&pattern)
        .replace("[*]", "*")
        .replace("[?]", "?");
    let Ok(glob) = globset::GlobBuilder::new(&pattern)
        .literal_separator(true)
        .backslash_escape(false)
        .build()
    else {
        return Vec::new();
    };
    let matcher = glob.compile_matcher();
    files
        .iter()
        .filter(|file| matcher.is_match(file))
        .cloned()
        .collect()
}
