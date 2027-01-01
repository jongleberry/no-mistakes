use crate::codebase::dependencies::graph::LinkedInputs;
use crate::codebase::ts_resolver::normalize_path;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

pub(super) fn record(
    base: &Path,
    name: &str,
    links: &LinkedInputs,
    files: &[PathBuf],
    testpaths: &mut Vec<(PathBuf, Vec<PathBuf>)>,
) {
    let path = normalize_path(&base.join(name));
    let mut add = |written: &Path| {
        let mut crossed = Vec::new();
        if let Some(target) = links
            .project_walk(written, false, |link| crossed.push(link.to_owned()))
            .pop()
        {
            testpaths.push((target, crossed));
        }
    };
    if !name.contains(['*', '?', '[']) {
        add(&path);
        return;
    }
    // Every alias starts at a directory link. If the glob stays under a
    // literal base, a matching alias must share that branch of the tree.
    // Keep the full scan for absolute or parent paths outside the base and
    // when the base itself could change meaning in the glob.
    if path.starts_with(base)
        && base.to_str().is_some_and(|s| globset::escape(s) == s)
        && !links
            .directory_links
            .iter()
            .any(|link| link.starts_with(base) || base.starts_with(link))
    {
        return;
    }
    let Ok(glob) = globset::GlobBuilder::new(&RepoPath::slash_os_display(&path))
        .literal_separator(true)
        .backslash_escape(false)
        .build()
    else {
        return;
    };
    let matcher = glob.compile_matcher();
    let mut seen_paths = crate::fx::FxHashSet::default();
    for alias in links.aliases_for_files(files) {
        if let Some(dir) = alias.ancestors().find(|dir| matcher.is_match(dir)) {
            if seen_paths.insert(dir.to_owned()) {
                add(dir);
            }
        }
    }
}

#[cfg(test)]
#[path = "python_testpaths_tests.rs"]
mod tests;
