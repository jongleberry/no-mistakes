enum SnapshotPathKind {
    Visible,
    Tracked,
    GitIndex,
}

struct ProjectedSnapshotPaths {
    visible: Arc<Vec<PathBuf>>,
    tracked: Arc<Vec<PathBuf>>,
    git_index: Arc<Vec<PathBuf>>,
}

/// Pre-resolved classification lookup for one snapshot scope.
/// Avoids repeating root normalization, scope-root mutex locks, and view
/// clones when classifying many paths under the same root.
pub(crate) struct SnapshotClassifier {
    view: Arc<SnapshotPathView>,
}

impl SnapshotClassifier {
    pub(crate) fn classification_for(&self, path: &Path) -> Option<FileClassification> {
        self.view
            .sources
            .inventory()
            .classification_for_path(path)
            .or_else(|| {
                self.view
                    .extra_classifications
                    .as_deref()
                    .and_then(|extra| extra.classification_for_path(path))
            })
    }
}

impl VisiblePathSnapshot {
    /// Restrict candidates to the tracked (or non-Git fallback) inventories
    /// for request scopes that have already been discovered.
    #[doc(hidden)]
    pub fn tracked_paths_from(&self, candidates: &[PathBuf]) -> Vec<PathBuf> {
        let scoped_views = self
            .scoped_views
            .lock()
            .expect("visible-path snapshot mutex poisoned");
        let mut tracked = Vec::new();
        for candidate in candidates {
            let path = normalize_discovery_path(candidate);
            if contains_path(&self.request_view.tracked_paths, &path) {
                tracked.push(path);
                continue;
            }
            for view in scoped_views.values() {
                let Some(view) = view.get() else {
                    continue;
                };
                if contains_path(&view.tracked_paths, &path) {
                    tracked.push(path);
                    break;
                }
            }
        }
        tracked
    }

    pub(crate) fn classifier_for(&self, root: &Path) -> SnapshotClassifier {
        SnapshotClassifier {
            view: self.path_view_for(root),
        }
    }

    #[doc(hidden)]
    pub fn classification_for(&self, root: &Path, path: &Path) -> Option<FileClassification> {
        self.classifier_for(root).classification_for(path)
    }

    /// Complete prepared Git index file membership, including sparse or locally
    /// deleted entries. These path names do not imply readable source text.
    #[doc(hidden)]
    pub fn git_index_paths_for(&self, root: &Path) -> Arc<Vec<PathBuf>> {
        let view = self.path_view_for(root);
        self.project_paths(root, &view, SnapshotPathKind::GitIndex)
    }

    fn project_paths(
        &self,
        root: &Path,
        view: &Arc<SnapshotPathView>,
        kind: SnapshotPathKind,
    ) -> Arc<Vec<PathBuf>> {
        // Request-view reuse and explicit supplied inventories retain their
        // canonical universe; additional shared Git views stay project-scoped.
        if Arc::ptr_eq(view, &self.request_view) {
            return match kind {
                SnapshotPathKind::Visible => view.visible_paths(),
                SnapshotPathKind::Tracked => Arc::clone(&view.tracked_paths),
                SnapshotPathKind::GitIndex => Arc::clone(&view.git_index_paths),
            };
        }
        let root = normalize_discovery_path(root);
        let projection = {
            let mut projections = self
                .projected_paths
                .lock()
                .expect("snapshot projection mutex poisoned");
            Arc::clone(projections.entry(root.clone()).or_default())
        };
        // Concurrent callers share one filtering pass and immutable arrays for
        // this project, while retaining the boundary's frozen source inventory.
        let paths = projection.get_or_init(|| {
            increment(&self.observer, "discovery.projections", 1);
            let filter = |paths: &[PathBuf]| {
                Arc::new(
                    paths
                        .iter()
                        .filter(|path| path.starts_with(&root))
                        .cloned()
                        .collect(),
                )
            };
            ProjectedSnapshotPaths {
                visible: filter(&view.visible_paths()),
                tracked: filter(&view.tracked_paths),
                git_index: filter(&view.git_index_paths),
            }
        });
        match kind {
            SnapshotPathKind::Visible => Arc::clone(&paths.visible),
            SnapshotPathKind::Tracked => Arc::clone(&paths.tracked),
            SnapshotPathKind::GitIndex => Arc::clone(&paths.git_index),
        }
    }
}

impl SnapshotPathView {
    fn visible_paths(&self) -> Arc<Vec<PathBuf>> {
        self.visible_paths
            .as_ref()
            .map(Arc::clone)
            .unwrap_or_else(|| self.sources.inventory().paths())
    }
}

fn normalized_index_paths(paths: &[PathBuf]) -> Arc<Vec<PathBuf>> {
    let mut paths = paths
        .iter()
        .map(|path| normalize_discovery_path(path))
        .collect::<Vec<_>>();
    sort_os_str_paths(&mut paths);
    paths.dedup();
    Arc::new(paths)
}

fn increment(
    observer: &Option<Arc<crate::diagnostics::InvocationObserver>>,
    metric: &'static str,
    amount: u64,
) {
    if let Some(observer) = observer {
        observer.increment(metric, amount);
    }
}
