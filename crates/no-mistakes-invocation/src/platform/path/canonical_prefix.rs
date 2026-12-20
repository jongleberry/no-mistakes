//! Request-scoped canonical-prefix caching gated on host path-spelling semantics.

use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

/// Caller-owned directory cache mapping lexical directories to verified canonical ones.
pub trait PrefixCache {
    fn get(&self, dir: &Path) -> Option<PathBuf>;
    fn insert_if_absent(&self, lexical: PathBuf, canonical: PathBuf);
}

/// Return a canonical path alias when it differs from `normalized`.
///
/// On case-sensitive hosts, a verified parent avoids re-canonicalizing ordinary
/// sibling files; symlinks, dot components, and unexpected IO errors fall back.
/// Case-insensitive hosts skip the prefix walk because `symlink_metadata` does
/// not prove the directory entry's case spelling.
pub fn cached_alias(
    cache: &impl PrefixCache,
    path: &Path,
    normalized: &Path,
    mut on_canonicalize: impl FnMut(),
) -> Option<PathBuf> {
    let reuse_prefix = super::metadata_proves_path_spelling();
    if reuse_prefix {
        if let Some(alias) = extend(cache, path, normalized) {
            return alias;
        }
    }
    on_canonicalize();
    let real = path
        .canonicalize()
        .ok()
        .map(|resolved| super::normalize_os_path(&resolved));
    if reuse_prefix {
        if let Some(real) = &real {
            remember(cache, path, real);
        }
    }
    real.filter(|real| real != normalized)
}

fn extend(cache: &impl PrefixCache, path: &Path, normalized: &Path) -> Option<Option<PathBuf>> {
    let (lexical_base, mut canonical) = nearest(cache, path)?;
    let suffix = path.strip_prefix(&lexical_base).ok()?;
    let mut lexical = lexical_base;
    let parts: Vec<_> = suffix.components().collect();
    for (index, component) in parts.iter().enumerate() {
        let Component::Normal(name) = component else {
            return None;
        };
        lexical.push(name);
        let last = index + 1 == parts.len();
        match std::fs::symlink_metadata(&lexical) {
            Ok(meta) if meta.file_type().is_symlink() => return None,
            Ok(meta) => {
                canonical.push(name);
                if !last && meta.is_dir() {
                    cache.insert_if_absent(lexical.clone(), canonical.clone());
                }
            }
            Err(err) if err.kind() == ErrorKind::NotFound => return Some(None),
            Err(_) => return None,
        }
    }
    let real = super::normalize_os_path(&canonical);
    Some((real != normalized).then_some(real))
}

fn nearest(cache: &impl PrefixCache, path: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut dir = path.parent()?.to_path_buf();
    loop {
        if let Some(found) = cache.get(&dir) {
            return Some((dir, found));
        }
        if !dir.pop() {
            return None;
        }
    }
}

fn remember(cache: &impl PrefixCache, path: &Path, real: &Path) {
    if let Some(parent) = path.parent() {
        let file_is_link =
            std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink());
        if !file_is_link && path.file_name() == real.file_name() {
            if let Some(real_parent) = real.parent() {
                let real_parent = super::normalize_os_path(real_parent);
                cache.insert_if_absent(parent.to_path_buf(), real_parent);
            }
        }
    }
    let mut ancestor = path.parent().map(Path::to_path_buf);
    while let Some(dir) = ancestor {
        if real.starts_with(&dir) {
            cache.insert_if_absent(dir.clone(), dir.clone());
        }
        ancestor = dir.parent().map(Path::to_path_buf);
    }
}

#[cfg(test)]
mod tests;
