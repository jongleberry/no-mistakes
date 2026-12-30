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
    let Ok(glob) = globset::GlobBuilder::new(&RepoPath::slash_os_display(&path))
        .literal_separator(true)
        .backslash_escape(false)
        .build()
    else {
        return;
    };
    let matcher = glob.compile_matcher();
    let mut seen_paths = crate::fx::FxHashSet::default();
    for file in files {
        for alias in links.directory_aliases(file) {
            if let Some(dir) = alias.ancestors().find(|dir| matcher.is_match(dir)) {
                if seen_paths.insert(dir.to_owned()) {
                    add(dir);
                }
            }
        }
    }
}
