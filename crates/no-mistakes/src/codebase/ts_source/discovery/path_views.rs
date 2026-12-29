struct DiscoveredClassifiedPathViews {
    visible: Vec<ClassifiedPath>,
    tracked: Vec<PathBuf>,
    git_index_paths: Vec<PathBuf>,
    skip_worktree: Vec<PathBuf>,
    visited_dirs: Vec<PathBuf>,
    metadata_stats: usize,
    git_index_available: bool,
}

fn discover_classified_path_views(root: &Path) -> DiscoveredClassifiedPathViews {
    try_discover_classified_path_views(root).unwrap_or_else(|_| DiscoveredClassifiedPathViews {
        visible: Vec::new(),
        tracked: Vec::new(),
        git_index_paths: Vec::new(),
        skip_worktree: Vec::new(),
        visited_dirs: Vec::new(),
        metadata_stats: 0,
        git_index_available: false,
    })
}

fn try_discover_classified_path_views(
    root: &Path,
) -> std::io::Result<DiscoveredClassifiedPathViews> {
    Ok(match git_ls_path_views(root)? {
        Some(views) => classify_git_path_views(root, views),
        None => {
            let (visible, visited_dirs) = discover_fallback_classified_paths(root);
            let tracked = visible.iter().map(|entry| entry.path.clone()).collect();
            DiscoveredClassifiedPathViews {
                visible,
                tracked,
                git_index_paths: Vec::new(),
                skip_worktree: Vec::new(),
                visited_dirs,
                metadata_stats: 0,
                git_index_available: false,
            }
        }
    })
}

fn classify_git_path_views(
    root: &Path,
    views: DiscoveredPathViews,
) -> DiscoveredClassifiedPathViews {
    let tracked_membership = views
        .tracked
        .into_iter()
        .map(|relative| crate::config::resolve(root, &relative))
        .collect::<HashSet<_>>();
    let (visible, metadata_stats) = file_inventory::classify_git_listed_paths(
        root,
        views
            .visible
            .into_iter()
            .map(|entry| (entry.path, entry.index_kind))
            .collect(),
    );
    let tracked = visible
        .iter()
        .filter(|entry| tracked_membership.contains(&entry.path))
        .map(|entry| entry.path.clone())
        .collect();
    DiscoveredClassifiedPathViews {
        visible,
        tracked,
        skip_worktree: views.skip_worktree.into_iter()
            .map(|path| crate::config::resolve(root, &path))
            .collect(),
        git_index_paths: views
            .git_index_paths
            .into_iter()
            .map(|path| crate::config::resolve(root, &path))
            .collect(),
        visited_dirs: Vec::new(),
        metadata_stats,
        git_index_available: true,
    }
}

fn discover_fallback_classified_paths(root: &Path) -> (Vec<ClassifiedPath>, Vec<PathBuf>) {
    let mut paths = Vec::new();
    let mut visited_dirs = Vec::new();
    let mut walker_root = root.to_path_buf();
    for entry in ignore_walk_builder(root)
        .hidden(false)
        .filter_entry(|entry| {
            if crate::invocation::check_timeout().is_err() {
                return false;
            }
            entry.depth() == 0
                || !entry
                    .file_type()
                    .is_some_and(|file_type| file_type.is_dir())
                || entry.file_name() != ".git"
        })
        .build()
        .take_while(|_| crate::invocation::check_timeout().is_ok())
        .flatten()
    {
        if entry.depth() == 0 {
            walker_root = entry.path().to_path_buf();
            continue;
        }
        let Some(file_type) = entry.file_type() else {
            continue;
        };
        let path = rebase_walk_path(root, &walker_root, entry.path());
        if file_type.is_dir() {
            visited_dirs.push(path);
        } else if file_type.is_file() || file_type.is_symlink() {
            paths.push(ClassifiedPath {
                path,
                classification: FileClassification::from_file_type(entry.path(), file_type),
            });
        }
    }
    paths.sort_by(|left, right| left.path.cmp(&right.path));
    paths.dedup_by(|left, right| left.path == right.path);
    (paths, visited_dirs)
}
