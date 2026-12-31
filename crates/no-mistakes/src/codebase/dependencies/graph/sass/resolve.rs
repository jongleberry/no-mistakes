use super::super::GraphFiles;
use crate::codebase::ts_resolver::normalize_path;
use std::path::{Path, PathBuf};

pub(super) fn resolve(
    files: &GraphFiles,
    from: &Path,
    roots: &[PathBuf],
    url: &str,
    import: bool,
) -> Result<PathBuf, String> {
    if !url.is_empty() && !url.contains(':') && !Path::new(url).is_absolute() {
        for root in from
            .parent()
            .into_iter()
            .chain(roots.iter().map(PathBuf::as_path))
        {
            let base = normalize_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
                root, url,
            ));
            if let Some(path) = find(files, &base, import, url)? {
                return Ok(path);
            }
            if let Some(path) = find(files, &base.join("index"), import, url)? {
                return Ok(path);
            }
        }
    }
    Err(format!("Unresolved Sass load: {url}"))
}

fn find(
    files: &GraphFiles,
    base: &Path,
    import: bool,
    url: &str,
) -> Result<Option<PathBuf>, String> {
    let Some(name) = base.file_name().and_then(|name| name.to_str()) else {
        return Ok(None);
    };
    let extension = base.extension().and_then(|ext| ext.to_str());
    let (stem, groups): (&str, &[&[&str]]) = match extension {
        Some(ext @ ("scss" | "sass" | "css")) => {
            return lookup(
                files,
                base,
                &name[..name.len() - ext.len() - 1],
                &[ext],
                import,
                url,
            );
        }
        _ => (name, &[&["sass", "scss"], &["css"]]),
    };
    for group in groups {
        if let Some(path) = lookup(files, base, stem, group, import, url)? {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

// Import-only files take priority for legacy imports. Within a tier both
// spellings compete, so never accept the first match without checking its peers.
fn lookup(
    files: &GraphFiles,
    base: &Path,
    stem: &str,
    extensions: &[&str],
    import: bool,
    url: &str,
) -> Result<Option<PathBuf>, String> {
    for suffix in import.then_some(".import").into_iter().chain([""]) {
        let mut found = None;
        for ext in extensions {
            for prefix in ["_", ""] {
                let candidate = base.with_file_name(format!("{prefix}{stem}{suffix}.{ext}"));
                if super::candidate(files, &candidate) && found.replace(candidate).is_some() {
                    return Err(format!("Ambiguous Sass load: {url}"));
                }
            }
        }
        if found.is_some() {
            return Ok(found);
        }
    }
    Ok(None)
}
