pub(crate) struct SkipDirMatcher {
    single_segments: HashSet<String>,
    relative_prefixes: Vec<no_mistakes_invocation::RepoPath>,
}

impl SkipDirMatcher {
    pub(crate) fn from_slice(extra_skip: &[String]) -> Self {
        Self::from_iter(extra_skip.iter().map(String::as_str))
    }

    pub(crate) fn from_iter<'a>(entries: impl IntoIterator<Item = &'a str>) -> Self {
        let mut single_segments = HashSet::new();
        let mut relative_prefixes = Vec::new();
        for entry in entries {
            Self::push_entry(entry, &mut single_segments, &mut relative_prefixes);
        }
        Self {
            single_segments,
            relative_prefixes,
        }
    }

    fn push_entry(
        entry: &str,
        single_segments: &mut HashSet<String>,
        relative_prefixes: &mut Vec<no_mistakes_invocation::RepoPath>,
    ) {
        let Ok(repo) = no_mistakes_invocation::RepoPath::parse(entry) else {
            return;
        };
        if repo.is_root() {
            return;
        }
        if repo.as_str().contains('/') {
            relative_prefixes.push(repo);
        } else {
            single_segments.insert(repo.as_str().to_string());
        }
    }

    pub(crate) fn matches(&self, root: &Path, path: &Path, include_builtin: bool) -> bool {
        let Some(rel) = no_mistakes_invocation::platform::path::strip_os_path_prefix(path, root)
        else {
            return false;
        };
        if has_skipped_component(rel, include_builtin, |name| {
            self.single_segments.contains(name)
        }) {
            return true;
        }
        if self.relative_prefixes.is_empty() {
            return false;
        }
        let Ok(repo_rel) = no_mistakes_invocation::RepoPath::from_relative_os_path(rel) else {
            return false;
        };
        self.relative_prefixes
            .iter()
            .any(|prefix| prefix.contains(&repo_rel))
    }

    /// Rebase repo-relative skip entries to a preserved root inside the
    /// repository. An entry that blocks the preserved root itself is rescinded
    /// so the root stays discoverable; an entry beneath it keeps its anchored
    /// meaning under the root; an unrelated entry cannot match inside it.
    /// Single-segment entries keep their any-component semantics: components
    /// belonging to the preserved root's own path never appear below it.
    pub(crate) fn rebased_for(&self, preserved_rel: &no_mistakes_invocation::RepoPath) -> Self {
        if preserved_rel.is_root() {
            return Self {
                single_segments: self.single_segments.clone(),
                relative_prefixes: self.relative_prefixes.clone(),
            };
        }
        let mut relative_prefixes = Vec::new();
        for prefix in &self.relative_prefixes {
            if prefix.contains(preserved_rel) {
                continue;
            }
            if !preserved_rel.contains(prefix) {
                continue;
            }
            let stripped = &prefix.as_str()[preserved_rel.as_str().len() + 1..];
            if let Ok(rebased) = no_mistakes_invocation::RepoPath::parse(stripped) {
                if !rebased.is_root() {
                    relative_prefixes.push(rebased);
                }
            }
        }
        Self {
            single_segments: self.single_segments.clone(),
            relative_prefixes,
        }
    }
}

fn has_skipped_component(
    rel: &Path,
    include_builtin: bool,
    extra: impl Fn(&str) -> bool,
) -> bool {
    if let Some(bytes) = no_mistakes_invocation::platform::path::plain_os_path_bytes(rel) {
        return bytes.split(|byte| *byte == b'/').any(|name| {
            (include_builtin && is_builtin_skip_bytes(name))
                || std::str::from_utf8(name).is_ok_and(&extra)
        });
    }
    rel.components().any(|component| {
        component.as_os_str().to_str().is_some_and(|name| {
            (include_builtin && is_builtin_skip_bytes(name.as_bytes())) || extra(name)
        })
    })
}

fn is_builtin_skip_bytes(name: &[u8]) -> bool {
    matches!(name.len(), 4 | 5 | 6 | 8 | 12)
        && SKIP_DIRS.iter().any(|dir| dir.as_bytes() == name)
}

/// Skip evaluation anchored at a preserved root inside the repository.
/// Repo-relative multi-segment entries keep their repository anchor: entries
/// blocking the preserved root itself are rescinded, entries beneath it are
/// re-anchored, and unrelated entries never match inside it.
pub(crate) fn is_under_skipped_dir_within_preserved(
    repo_root: &Path,
    preserved_root: &Path,
    path: &Path,
    extra_skip: &HashSet<&str>,
) -> bool {
    let matcher = SkipDirMatcher::from_iter(extra_skip.iter().copied());
    if preserved_root == repo_root {
        return matcher.matches(preserved_root, path, true);
    }
    let Ok(rel) = preserved_root.strip_prefix(repo_root) else {
        return matcher.matches(preserved_root, path, true);
    };
    let Ok(repo_rel) = no_mistakes_invocation::RepoPath::from_relative_os_path(rel) else {
        return matcher.matches(preserved_root, path, true);
    };
    matcher
        .rebased_for(&repo_rel)
        .matches(preserved_root, path, true)
}

#[doc(hidden)]
pub fn is_under_skipped_dir(root: &Path, path: &Path, extra_skip: &HashSet<&str>) -> bool {
    let Some(rel) = no_mistakes_invocation::platform::path::strip_os_path_prefix(path, root)
    else {
        return false;
    };
    if has_skipped_component(rel, true, |name| extra_skip.contains(name)) {
        return true;
    }
    let Ok(repo_rel) = no_mistakes_invocation::RepoPath::from_relative_os_path(rel) else {
        return false;
    };
    extra_skip.iter().any(|entry| {
        no_mistakes_invocation::RepoPath::parse(entry)
            .is_ok_and(|prefix| !prefix.is_root() && prefix.contains(&repo_rel))
    })
}

pub fn is_under_configured_skip_directories(
    root: &Path,
    path: &Path,
    extra_skip: &[String],
) -> bool {
    if extra_skip.is_empty() {
        return false;
    }
    let root = normalize_discovery_path(root);
    let path = normalize_discovery_path(path);
    SkipDirMatcher::from_slice(extra_skip).matches(&root, &path, false)
}

pub(crate) fn filter_paths_by_configured_skip_directories(
    root: &Path,
    extra_skip: &[String],
    paths: &[PathBuf],
) -> Vec<PathBuf> {
    if extra_skip.is_empty() {
        return paths.to_vec();
    }
    let root = normalize_discovery_path(root);
    let matcher = SkipDirMatcher::from_slice(extra_skip);
    paths
        .iter()
        .filter(|path| !matcher.matches(&root, path, false))
        .cloned()
        .collect()
}

pub fn discover_with_extensions(
    root: &Path,
    extra_skip: &[String],
    extensions: &[&str],
) -> Vec<PathBuf> {
    discover_files(root, extra_skip)
        .into_iter()
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| extensions.contains(&ext))
        })
        .collect()
}

pub fn discover_with_basenames(
    root: &Path,
    extra_skip: &[String],
    basenames: &[&str],
) -> Vec<PathBuf> {
    discover_files(root, extra_skip)
        .into_iter()
        .filter(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| basenames.contains(&n))
        })
        .collect()
}

pub use no_mistakes_ts_analysis::text::line_number;
