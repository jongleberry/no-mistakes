fn resource_resolution_key(
    root: &Path,
    consumer: &Path,
    call: &ResourceCall,
) -> ResourceResolutionKey {
    match call.kind {
        ResourceCallKind::ReadFile | ResourceCallKind::ReadFileSync => {
            ResourceResolutionKey::Exact(resolve_resource_path(root, consumer, &call.path))
        }
        ResourceCallKind::ReadDirectory | ResourceCallKind::ReadDirectorySync => {
            ResourceResolutionKey::Directory(resolve_resource_path(root, consumer, &call.path))
        }
        ResourceCallKind::ModuleUrl | ResourceCallKind::WorkerUrl => {
            ResourceResolutionKey::Emitted(resolve_resource_path(root, consumer, &call.path))
        }
        ResourceCallKind::Glob | ResourceCallKind::GlobSync => {
            if let Some(key) = module_glob_key(consumer, &call.path) {
                return key;
            }
            let cwd = call
                .cwd
                .as_ref()
                .map(|cwd| resolve_resource_path(root, consumer, cwd))
                .unwrap_or(root.to_path_buf());
            let pattern = normalize_glob_pattern(&call.path.value);
            ResourceResolutionKey::Glob { cwd, pattern }
        }
    }
}

/// A glob relative to its module searches from the module's folder and ignores
/// `cwd`. The folder stays a path, because `app/[slug]` is a name and not a class.
fn module_glob_key(consumer: &Path, path: &ResourcePath) -> Option<ResourceResolutionKey> {
    if path.base != ResourcePathBase::SourceModule {
        return None;
    }
    let pattern = normalize_glob_pattern(&path.value);
    let pattern = crate::codebase::ts_resolver::normalize_path(Path::new(&pattern));
    let pattern = no_mistakes_invocation::RepoPath::slash_portable_display(&pattern);
    let (cwd, pattern) = split_glob_directory(consumer.parent()?, &pattern)?;
    Some(ResourceResolutionKey::Glob { cwd, pattern })
}

fn resolve_resource_path(root: &Path, consumer: &Path, path: &ResourcePath) -> PathBuf {
    let raw = no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(&path.value));
    let candidate = PathBuf::from(raw);
    let base = match path.base {
        ResourcePathBase::AnalysisRoot => root,
        ResourcePathBase::SourceModule => consumer.parent().unwrap_or(root),
    };
    let resolved = if candidate.is_absolute() {
        candidate
    } else {
        base.join(candidate)
    };
    crate::codebase::ts_resolver::normalize_path(&resolved)
}

fn normalize_glob_pattern(pattern: &str) -> String {
    let mut normalized = no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(pattern));
    while let Some(stripped) = normalized.strip_prefix("./") {
        normalized = stripped.to_string();
    }
    normalized
}

/// The targets of `key`, or `None` when its glob cannot be parsed. `candidates`
/// is in byte order.
fn expand_resource_key(
    key: &ResourceResolutionKey,
    candidates: &[PathBuf],
) -> Option<Vec<PathBuf>> {
    matching_targets(key, key_candidates(key, candidates))
}

/// The range of byte-ordered `candidates` that holds every target of `key`.
fn key_candidates<'a>(key: &ResourceResolutionKey, candidates: &'a [PathBuf]) -> &'a [PathBuf] {
    match key {
        ResourceResolutionKey::Exact(path) => exact_candidate(path, candidates),
        ResourceResolutionKey::Emitted(path) => {
            // The list is in byte order: `x.js`, `x.ts`, `x.tsx`.
            let paths = crate::codebase::ts_resolver::emitted_module_paths(path);
            let last = paths.last().unwrap_or(path).as_os_str();
            let start = candidates.partition_point(|candidate| candidate.as_os_str() < path.as_os_str());
            let end = candidates.partition_point(|candidate| candidate.as_os_str() <= last);
            &candidates[start..end]
        }
        ResourceResolutionKey::Directory(directory) => paths_with_prefix(candidates, directory),
        ResourceResolutionKey::Glob { cwd, pattern } => {
            let directory = cwd.join(literal_directory(pattern));
            let directory = crate::codebase::ts_resolver::normalize_path(&directory);
            paths_with_prefix(candidates, &directory)
        }
    }
}

fn exact_candidate<'a>(path: &Path, candidates: &'a [PathBuf]) -> &'a [PathBuf] {
    let found = candidates
        .binary_search_by(|candidate| crate::codebase::ts_source::cmp_os_str_paths(candidate, path));
    found.map_or(&[], |index| &candidates[index..=index])
}

/// The directories that a glob spells out. Every match is below them. The last
/// slash stays, because alone it is the root, and `:` ends a Windows drive.
fn literal_directory(pattern: &str) -> &str {
    let literal = pattern.find(|c: char| !c.is_ascii_alphanumeric() && !"/._-:".contains(c));
    let literal = &pattern[..literal.unwrap_or(pattern.len())];
    literal.rfind('/').map_or("", |end| &literal[..=end])
}

fn matching_targets(key: &ResourceResolutionKey, candidates: &[PathBuf]) -> Option<Vec<PathBuf>> {
    let candidates = candidates.iter();
    let mut targets: Vec<_> = match key {
        ResourceResolutionKey::Exact(path) => {
            candidates.filter(|candidate| *candidate == path).cloned().collect()
        }
        // The file and its source can both exist. A change to either counts.
        ResourceResolutionKey::Emitted(path) => {
            let paths = crate::codebase::ts_resolver::emitted_module_paths(path);
            candidates.filter(|candidate| paths.contains(candidate)).cloned().collect()
        }
        ResourceResolutionKey::Directory(directory) => candidates
            .filter(|candidate| candidate.parent() == Some(directory))
            .cloned()
            .collect(),
        ResourceResolutionKey::Glob { cwd, pattern } => glob_targets(candidates, cwd, pattern)?,
    };
    targets.sort();
    targets.dedup();
    Some(targets)
}

fn glob_targets(
    candidates: std::slice::Iter<'_, PathBuf>,
    cwd: &Path,
    pattern: &str,
) -> Option<Vec<PathBuf>> {
    let mut builder = GlobBuilder::new(pattern);
    builder.literal_separator(true);
    let matcher = builder.build().ok()?.compile_matcher();
    let matches_absolute_path = Path::new(pattern).is_absolute();
    let targets = candidates
        .filter(|candidate| {
            let target = if matches_absolute_path {
                Some(candidate.as_path())
            } else {
                candidate.strip_prefix(cwd).ok()
            };
            target.is_some_and(|path| {
                matcher.is_match(no_mistakes_invocation::RepoPath::slash_portable_display(path))
            })
        })
        .cloned()
        .collect();
    Some(targets)
}

/// Preserve the lexical path stored in the graph, but never permit a visible
/// path that resolves through a symlink outside the analysis root to become a
/// resource target. Deleted tracked paths have no canonical target, so their
/// nearest existing ancestor establishes containment for the phantom node.
/// This bounded validation runs once per inventory.
fn safe_resource_candidates(root: &Path, candidates: &[PathBuf]) -> Vec<PathBuf> {
    let Some(canonical_root) = std::fs::canonicalize(root).ok() else {
        return Vec::new();
    };
    let mut safe = candidates
        .par_iter()
        .filter(|candidate| {
            std::fs::canonicalize(candidate)
                .ok()
                .or_else(|| {
                    candidate
                        .ancestors()
                        .skip(1)
                        .find_map(|ancestor| std::fs::canonicalize(ancestor).ok())
                })
                .is_some_and(|target| target.starts_with(&canonical_root))
        })
        .cloned()
        .collect::<Vec<_>>();
    crate::codebase::ts_source::sort_os_str_paths(&mut safe);
    safe.dedup();
    safe
}
