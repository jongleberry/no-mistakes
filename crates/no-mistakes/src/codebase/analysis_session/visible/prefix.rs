use super::{AnalysisSession, Arc, Path, PathBuf};
use std::io::ErrorKind;

pub(super) type PrefixMap = dashmap::DashMap<PathBuf, PathBuf, rustc_hash::FxBuildHasher>;

/// Same alias as `canonical_alias`. A verified parent avoids walking ancestors
/// again; symlinks, dot components, and unexpected IO errors fall back.
/// Case-insensitive hosts skip the prefix walk: metadata does not prove spelling.
pub(super) fn cached_alias(
    session: &AnalysisSession,
    path: &Path,
    normalized: &Path,
) -> Option<Arc<Path>> {
    let reuse_prefix = no_mistakes_invocation::platform::path::metadata_proves_path_spelling();
    if reuse_prefix {
        if let Some(alias) = extend(session, path, normalized) {
            return alias;
        }
    }
    session.increment("resolver.visible_canonicalize_calls", 1);
    let real = path
        .canonicalize()
        .ok()
        .map(|path| crate::codebase::ts_resolver::normalize_path(&path));
    if reuse_prefix {
        if let Some(real) = &real {
            remember(session, path, real);
        }
    }
    real.filter(|real| real != normalized)
        .map(Arc::<Path>::from)
}

fn extend(session: &AnalysisSession, path: &Path, normalized: &Path) -> Option<Option<Arc<Path>>> {
    let (lexical_base, mut canonical) = nearest(session, path)?;
    let suffix = path.strip_prefix(&lexical_base).ok()?;
    let mut lexical = lexical_base;
    let parts: Vec<_> = suffix.components().collect();
    for (index, component) in parts.iter().enumerate() {
        let std::path::Component::Normal(name) = component else {
            return None;
        };
        lexical.push(name);
        let last = index + 1 == parts.len();
        match std::fs::symlink_metadata(&lexical) {
            Ok(meta) if meta.file_type().is_symlink() => return None,
            Ok(meta) => {
                canonical.push(name);
                if !last && meta.is_dir() {
                    session
                        .visible_scopes()
                        .prefixes
                        .entry(lexical.clone())
                        .or_insert_with(|| canonical.clone());
                }
            }
            Err(err) if err.kind() == ErrorKind::NotFound => return Some(None),
            Err(_) => return None,
        }
    }
    let real = crate::codebase::ts_resolver::normalize_path(&canonical);
    Some((real != normalized).then(|| Arc::<Path>::from(real)))
}

fn nearest(session: &AnalysisSession, path: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut dir = path.parent()?.to_path_buf();
    loop {
        if let Some(found) = session.visible_scopes().prefixes.get(&dir) {
            return Some((dir, found.clone()));
        }
        if !dir.pop() {
            return None;
        }
    }
}

fn remember(session: &AnalysisSession, path: &Path, real: &Path) {
    let prefixes = &session.visible_scopes().prefixes;
    if let Some(parent) = path.parent() {
        let file_is_link =
            std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink());
        if !file_is_link && path.file_name() == real.file_name() {
            if let Some(real_parent) = real.parent() {
                let real_parent = crate::codebase::ts_resolver::normalize_path(real_parent);
                prefixes.entry(parent.to_path_buf()).or_insert(real_parent);
            }
        }
    }
    let mut ancestor = path.parent().map(Path::to_path_buf);
    while let Some(dir) = ancestor {
        if real.starts_with(&dir) {
            prefixes.entry(dir.clone()).or_insert_with(|| dir.clone());
        }
        ancestor = dir.parent().map(Path::to_path_buf);
    }
}
