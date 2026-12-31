impl VisiblePathSnapshot {
    /// Unlike a supplied graph universe, a partial check must distinguish
    /// tracked files from untracked files in the named subset.
    pub(crate) fn for_check_files(&self, root: &Path, selected: &[PathBuf]) -> Self {
        let mut subset = self.with_request_paths(root, selected);
        subset.authoritative_tracked_paths = true;
        let view = Arc::get_mut(&mut subset.request_view).expect("new snapshot is exclusive");
        view.tracked_paths = Arc::new(self.tracked_paths_from(&view.visible_paths()));
        view.git_index_paths = Arc::clone(&view.tracked_paths);
        view.git_index_available = self.git_index_available_for(root);
        subset
    }

    pub(crate) fn policy_projection(&self) -> Self {
        let view = &self.request_view;
        Self {
            request_root: self.request_root.clone(),
            authoritative_tracked_paths: self.authoritative_tracked_paths,
            request_view: Arc::new(SnapshotPathView {
                sources: Arc::new(view.sources.projection()),
                visible_paths: view.visible_paths.clone(),
                extra_classifications: view.extra_classifications.clone(),
                tracked_paths: view.tracked_paths.clone(),
                git_index_paths: view.git_index_paths.clone(),
                visited_dirs: view.visited_dirs.clone(),
                git_index_available: view.git_index_available,
            }),
            scoped_views: Mutex::default(),
            scope_roots: Mutex::default(),
            projected_paths: Mutex::default(),
            sveltekit_workspaces: Mutex::default(),
            observer: self.observer.clone(),
        }
    }

    /// Supplied subsets may share a full source store without covering it.
    pub(crate) fn has_complete_request_inventory(&self) -> bool {
        self.request_view.visible_paths.is_none()
            && self.request_view.sources.inventory_is_complete()
    }

    /// Build a request snapshot from candidates already discovered by the
    /// caller. Graph requests use this to share their canonical file set with
    /// specialized collectors instead of starting a second repository scan.
    #[doc(hidden)]
    pub fn from_paths(request_root: &Path, request_paths: &[PathBuf]) -> Self {
        let normalized_request_root = normalize_discovery_path(request_root);
        Self {
            request_root: normalized_request_root,
            authoritative_tracked_paths: false,
            request_view: snapshot_path_view_from_paths(request_paths, None),
            scoped_views: Mutex::new(HashMap::new()),
            scope_roots: Mutex::new(HashMap::new()),
            projected_paths: Mutex::new(HashMap::new()),
            sveltekit_workspaces: Mutex::new(HashMap::new()),
            observer: None,
        }
    }

    /// Build a snapshot from the caller's authoritative tracked-file inventory.
    /// Every configured scope retains that supplied inventory, including nested
    /// and external Git roots, instead of discovering a competing list.
    #[doc(hidden)]
    pub fn from_tracked_paths(request_root: &Path, request_paths: &[PathBuf]) -> Self {
        let mut snapshot = Self::from_paths(request_root, request_paths);
        snapshot.authoritative_tracked_paths = true;
        Arc::get_mut(&mut snapshot.request_view)
            .expect("new snapshot view is exclusively owned")
            .git_index_available = true;
        snapshot
    }

    /// Build a bounded view of this snapshot restricted to `request_paths`,
    /// reusing this snapshot's prepared `SourceStore`, file classifications,
    /// and diagnostics observer instead of re-statting paths or allocating a
    /// fresh source store.
    #[doc(hidden)]
    pub fn with_request_paths(&self, request_root: &Path, request_paths: &[PathBuf]) -> Self {
        let normalized_request_root = normalize_discovery_path(request_root);
        let sources = self.source_store_for(&normalized_request_root);
        let paths = normalized_index_paths(request_paths);
        let missing = paths_missing_from_sorted(&paths, &sources.inventory().paths());
        let extra_classifications =
            (!missing.is_empty()).then(|| Arc::new(FileInventory::from_paths(&missing)));
        let request_view = Arc::new(SnapshotPathView {
            sources,
            visible_paths: Some(Arc::clone(&paths)),
            extra_classifications,
            tracked_paths: Arc::clone(&paths),
            git_index_paths: paths,
            visited_dirs: Arc::new(Vec::new()),
            git_index_available: false,
        });
        Self {
            request_root: normalized_request_root,
            authoritative_tracked_paths: false,
            request_view,
            scoped_views: Mutex::new(HashMap::new()),
            scope_roots: Mutex::new(HashMap::new()),
            projected_paths: Mutex::new(HashMap::new()),
            sveltekit_workspaces: Mutex::new(HashMap::new()),
            observer: self.observer.clone(),
        }
    }
}

fn paths_missing_from_sorted(candidates: &[PathBuf], existing: &[PathBuf]) -> Vec<PathBuf> {
    let mut missing = Vec::new();
    let mut existing_index = 0usize;
    for candidate in candidates {
        while existing_index < existing.len()
            && cmp_os_str_paths(&existing[existing_index], candidate).is_lt()
        {
            existing_index += 1;
        }
        if existing
            .get(existing_index)
            .is_some_and(|present| present == candidate)
        {
            existing_index += 1;
        } else {
            missing.push(candidate.clone());
        }
    }
    missing
}

fn snapshot_path_view_from_paths(
    paths: &[PathBuf],
    observer: Option<Arc<crate::diagnostics::InvocationObserver>>,
) -> Arc<SnapshotPathView> {
    let inventory = Arc::new(FileInventory::from_paths(paths));
    let tracked_paths = inventory.paths();
    Arc::new(SnapshotPathView {
        sources: Arc::new(SourceStore::new_observed(inventory, observer)),
        visible_paths: None,
        extra_classifications: None,
        tracked_paths,
        git_index_paths: normalized_index_paths(paths),
        visited_dirs: Arc::new(Vec::new()),
        git_index_available: false,
    })
}
