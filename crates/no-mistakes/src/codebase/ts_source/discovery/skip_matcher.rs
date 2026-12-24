#[derive(Clone)]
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
        let Ok(rel) = path.strip_prefix(root) else {
            return false;
        };
        if rel.components().any(|component| {
            component.as_os_str().to_str().is_some_and(|name| {
                (include_builtin && SKIP_DIRS.contains(&name))
                    || self.single_segments.contains(name)
            })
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

/// Rebase repo-relative skip entries for evaluation anchored at `anchor`,
/// which may be the repository root or a preserved/project root beneath it.
/// Multi-segment path entries keep their repository anchor; entries blocking
/// the anchor itself are rescinded so the anchor stays discoverable. Anchors
/// outside the repository cannot rebase and keep the entries as they are.
pub(crate) fn rebased_for_anchor(
    repo_root: &Path,
    anchor: &Path,
    matcher: &SkipDirMatcher,
) -> SkipDirMatcher {
    if anchor == repo_root {
        return matcher.clone();
    }
    anchor
        .strip_prefix(repo_root)
        .ok()
        .and_then(|rel| no_mistakes_invocation::RepoPath::from_relative_os_path(rel).ok())
        .map(|repo_rel| matcher.rebased_for(&repo_rel))
        .unwrap_or_else(|| matcher.clone())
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
    rebased_for_anchor(repo_root, preserved_root, &matcher).matches(preserved_root, path, true)
}

pub(crate) fn is_under_skipped_dir(root: &Path, path: &Path, extra_skip: &HashSet<&str>) -> bool {
    let Ok(rel) = path.strip_prefix(root) else {
        return false;
    };
    if rel.components().any(|component| {
        component
            .as_os_str()
            .to_str()
            .is_some_and(|name| SKIP_DIRS.contains(&name) || extra_skip.contains(name))
    }) {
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
