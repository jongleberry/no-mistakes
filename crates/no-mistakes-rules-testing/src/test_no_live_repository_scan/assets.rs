use no_mistakes_invocation::platform::path::is_windows_host;
use no_mistakes_invocation::RepoPath;
use no_mistakes_ts_facts::module_facts::arguments::{PathAnchor, PathOrigin};
use std::path::{Path, PathBuf};

fn parts(path: &Path) -> Vec<String> {
    RepoPath::slash_portable_cow(path)
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .map(str::to_owned)
        .collect()
}

pub fn contains(root: &str, path: &Path) -> bool {
    let root = Path::new(root);
    path.starts_with(root.strip_prefix(".").unwrap_or(root))
}

/// Project the fixed base of a scan with a working-directory-independent anchor.
pub fn scan_base(
    origin: &PathOrigin,
    root: &Path,
    file: &Path,
    glob: bool,
    node_glob: bool,
) -> Option<PathBuf> {
    if origin.dynamic
        || origin.inexact_components
        || origin.raw_parent_steps
        || (origin.ambiguous_segments && !is_windows_host())
        || origin.env.is_some()
        || origin.param.is_some()
    {
        return None;
    }
    let mut path = match origin.anchor {
        PathAnchor::Module => parts(file.parent()?.strip_prefix(root).ok()?),
        PathAnchor::Absolute => Vec::new(),
        _ => return None,
    };
    let segments = if origin.anchor == PathAnchor::Absolute {
        origin.segments.strip_prefix(parts(root).as_slice())?
    } else {
        &origin.segments
    };
    for (index, segment) in segments.iter().enumerate() {
        if glob && segment.contains(['*', '?']) {
            // A wildcard directory can follow links beyond the canonicalized prefix.
            if index + 1 < segments.len()
                || segment == "**"
                || (!node_glob && segment.contains("**"))
            {
                return None;
            }
            break;
        }
        if segment == ".." {
            path.pop()?;
        } else {
            path.push(segment.clone());
        }
    }
    Some(PathBuf::from(path.join("/")))
}
