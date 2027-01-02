pub use no_mistakes_rule_kernel::paths::{relative_slash_path, relative_slash_path_cow};
pub(crate) use no_mistakes_rule_kernel::paths::{is_portably_absolute_path, normalize_discovery_path};
pub const TS_JS_EXTENSIONS: &[&str] = &["js", "jsx", "mjs", "mts", "cjs", "cts", "ts", "tsx"];
pub use no_mistakes_ts_analysis::text::{is_skipped_dir, SKIP_DIRS};

/// Walk all non-ignored files under `root`.
///
/// Uses the `ignore` crate so `.gitignore` rules and hidden directories are
/// excluded, except `.github` because CI workflow analysis needs those files
/// when no `.git` metadata is available. `node_modules` is also always excluded
/// as a safety net for repos where it is not gitignored.
///
/// `extra_skip` is an optional list of additional directory names to prune
/// (e.g. `config.filesystem.skip_directories`).
pub fn walk_files(root: &Path, extra_skip: &[String]) -> Vec<PathBuf> {
    let extra_skip: HashSet<String> = extra_skip.iter().cloned().collect();

    let mut files = walk_non_ignored_files(root, &extra_skip);
    files.extend(walk_github_workflow_files(root, &extra_skip));
    sort_dedup(files)
}

fn sort_dedup(mut files: Vec<PathBuf>) -> Vec<PathBuf> {
    if !files.is_empty() {
        files.sort();
        files.dedup();
    }
    files
}

fn walk_non_ignored_files(root: &Path, extra_skip: &HashSet<String>) -> Vec<PathBuf> {
    let entry_matcher =
        std::sync::Arc::new(SkipDirMatcher::from_iter(extra_skip.iter().map(String::as_str)));
    let file_matcher = std::sync::Arc::clone(&entry_matcher);
    let entry_root = root.to_path_buf();
    ignore_walk_builder(root)
        .hidden(true)
        .filter_entry(move |e| {
            !(e.depth() > 0
                && e.file_type().is_some_and(|ft| ft.is_dir())
                && entry_matcher.matches(&entry_root, e.path(), true))
        })
        .build()
        .take_while(|_| crate::invocation::check_timeout().is_ok())
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_some_and(|ft| ft.is_file()))
        .map(|e| normalize_discovery_path(e.path()))
        .filter(|path| !file_matcher.matches(root, path, true))
        .collect()
}

fn walk_github_workflow_files(root: &Path, extra_skip: &HashSet<String>) -> Vec<PathBuf> {
    let github = crate::config::resolve(root, Path::new(".github"));
    if !std::fs::symlink_metadata(github)
        .ok()
        .is_some_and(|metadata| metadata.file_type().is_dir())
    {
        return Vec::new();
    }

    let entry_matcher = SkipDirMatcher::from_iter(extra_skip.iter().map(String::as_str));
    let entry_root = root.to_path_buf();
    let filter_root = root.to_path_buf();
    let file_root = root.to_path_buf();
    ignore_walk_builder(root)
        .hidden(false)
        .filter_entry(move |e| {
            let allowed_directory = !(e.depth() > 0
                && e.file_type().is_some_and(|ft| ft.is_dir())
                && entry_matcher.matches(&entry_root, e.path(), true));
            allowed_directory
                && (e.depth() == 0 || is_github_workflows_prefix(&filter_root, e.path()))
        })
        .build()
        .take_while(|_| crate::invocation::check_timeout().is_ok())
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_some_and(|ft| ft.is_file()))
        .filter(|e| is_github_workflows_prefix(&file_root, e.path()))
        .map(|e| normalize_discovery_path(e.path()))
        .collect()
}

fn is_github_workflows_prefix(root: &Path, path: &Path) -> bool {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let mut components = rel
        .components()
        .filter_map(|component| component.as_os_str().to_str().filter(|name| *name != "."));

    if components.next() != Some(".github") {
        return false;
    }

    matches!(components.next(), None | Some("workflows"))
}

/// Return git-visible files as absolute paths. Falls back to the ignore-based
/// walker outside git repositories so unit tests and ad-hoc directories still
/// behave sensibly.
pub fn discover_files(root: &Path, extra_skip: &[String]) -> Vec<PathBuf> {
    let visible_paths = discover_visible_paths(root);
    discover_files_from_visible(root, extra_skip, &visible_paths)
}

/// Filter a request-scoped visible-path snapshot using the standard source
/// discovery exclusions without walking the filesystem again.
pub fn discover_files_from_visible(
    root: &Path,
    extra_skip: &[String],
    visible_paths: &[PathBuf],
) -> Vec<PathBuf> {
    let root = normalize_discovery_path(root);
    let matcher = SkipDirMatcher::from_slice(extra_skip);
    visible_paths
        .iter()
        .take_while(|_| crate::invocation::check_timeout().is_ok())
        .map(|path| normalized_visible_path(path))
        .filter(|path| no_mistakes_invocation::platform::path::os_path_starts_with(path, &root))
        .filter(|path| !matcher.matches(&root, path, true))
        .collect()
}

/// Apply only configured directory exclusions to an already-discovered source
/// universe. This keeps request preparation single-pass when the canonical
/// graph inventory has already applied the built-in discovery exclusions.
pub fn filter_discovered_files_by_skip_directories(
    root: &Path,
    extra_skip: &[String],
    files: &[PathBuf],
) -> Vec<PathBuf> {
    filter_paths_by_configured_skip_directories(root, extra_skip, files)
}

// Git paths use `/` even on Windows. Normalize native separators before
// byte-identity visible membership probes compare resolver candidates.
fn normalized_visible_path(path: &Path) -> PathBuf {
    no_mistakes_invocation::platform::path::normalize_visible_os_path(
        path,
        normalize_discovery_path,
    )
}

pub fn discover_source_files(root: &Path, extra_skip: &[String]) -> Vec<PathBuf> {
    let visible_paths = discover_visible_paths(root);
    discover_source_files_from_visible(root, extra_skip, &visible_paths)
}

/// Return TypeScript/JavaScript files from a request-scoped visible snapshot.
pub fn discover_source_files_from_visible(
    root: &Path,
    extra_skip: &[String],
    visible_paths: &[PathBuf],
) -> Vec<PathBuf> {
    discover_files_from_visible(root, extra_skip, visible_paths)
        .into_iter()
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| TS_JS_EXTENSIONS.contains(&ext))
        })
        .collect()
}

include!("discovery/skip_components.rs");
include!("discovery/helpers.rs");
include!("discovery/path_entry.rs");
include!("discovery/ignore_walk.rs");
include!("discovery/visible.rs");
include!("discovery/git_ls.rs");
include!("discovery/path_views.rs");
include!("discovery/skipped_candidates.rs");
include!("discovery/build_output.rs");
