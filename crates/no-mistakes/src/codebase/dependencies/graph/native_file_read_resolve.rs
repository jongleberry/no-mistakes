use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

/// Indexes visible repository files so statically extracted native file-read
/// paths resolve without touching the filesystem or inventing bare-name matches.
pub(crate) struct NativeFileReadIndex<'a> {
    root: &'a Path,
    exact: FxHashSet<&'a Path>,
    by_suffix: FxHashMap<String, Vec<&'a Path>>,
}

impl<'a> NativeFileReadIndex<'a> {
    pub(crate) fn new(root: &'a Path, resource_candidates: &'a [PathBuf]) -> Self {
        let mut exact = FxHashSet::default();
        let mut by_suffix: FxHashMap<String, Vec<&'a Path>> = FxHashMap::default();
        for candidate in resource_candidates {
            let path = candidate.as_path();
            exact.insert(path);
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            let slash = RepoPath::slash_portable_display(relative);
            let parts: Vec<&str> = slash.split('/').filter(|part| !part.is_empty()).collect();
            // Require at least two segments so bare filenames never create
            // speculative links across unrelated directories.
            if parts.len() < 2 {
                continue;
            }
            for start in 0..=parts.len() - 2 {
                let suffix = parts[start..].join("/");
                by_suffix.entry(suffix).or_default().push(path);
            }
        }
        Self {
            root,
            exact,
            by_suffix,
        }
    }

    pub(crate) fn resolve(
        &self,
        reader: &Path,
        owner_root: Option<&Path>,
        raw_segments: &[String],
    ) -> Vec<&'a Path> {
        let Some(segments) = normalize_segments(raw_segments) else {
            return Vec::new();
        };
        let rel = PathBuf::from(segments.join("/"));
        let mut hits: Vec<&'a Path> = Vec::new();
        if segments[0] == ".." {
            self.push_relative_exact(reader.parent(), &rel, &mut hits);
            if owner_root != reader.parent() {
                self.push_relative_exact(owner_root, &rel, &mut hits);
            }
            hits.sort_unstable();
            hits.dedup();
            return hits;
        }
        let from_root = normalize_path(&self.root.join(&rel));
        if let Some(&path) = self.exact.get(from_root.as_path()) {
            return vec![path];
        }
        self.push_relative_exact(reader.parent(), &rel, &mut hits);
        if owner_root != reader.parent() {
            self.push_relative_exact(owner_root, &rel, &mut hits);
        }
        if !hits.is_empty() {
            hits.sort_unstable();
            hits.dedup();
            return hits;
        }
        if segments.len() >= 2 && !segments.iter().any(|segment| segment == "..") {
            let key = segments.join("/");
            if let Some(matches) = self.by_suffix.get(&key) {
                hits.extend(matches.iter().copied());
                hits.sort_unstable();
                hits.dedup();
            }
        }
        hits
    }

    fn push_relative_exact(
        &self,
        base: Option<&Path>,
        rel: &Path,
        hits: &mut Vec<&'a Path>,
    ) {
        let Some(base) = base else {
            return;
        };
        let candidate = normalize_path(&base.join(rel));
        if let Some(&path) = self.exact.get(candidate.as_path()) {
            hits.push(path);
        }
    }
}

fn normalize_segments(raw_segments: &[String]) -> Option<Vec<String>> {
    if raw_segments.is_empty() {
        return None;
    }
    let first = raw_segments[0].trim();
    if is_absolute_or_url(first) {
        return None;
    }
    let mut out = Vec::new();
    for raw in raw_segments {
        if raw.contains(['\0', '*', '?', '{', '}', '$']) {
            return None;
        }
        for part in raw.split(['/', '\\']) {
            if part.is_empty() || part == "." {
                continue;
            }
            if part == ".." {
                if out.last().is_some_and(|prev: &String| prev != "..") {
                    out.pop();
                } else {
                    out.push("..".to_string());
                }
            } else {
                out.push(part.to_string());
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

fn is_absolute_or_url(value: &str) -> bool {
    if value.starts_with('/') || value.starts_with('\\') {
        return true;
    }
    let lower = value.to_ascii_lowercase();
    if lower.starts_with("http:") || lower.starts_with("https:") || lower.starts_with("file:") {
        return true;
    }
    let bytes = value.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "native_file_read_resolve_tests.rs"]
mod tests;
