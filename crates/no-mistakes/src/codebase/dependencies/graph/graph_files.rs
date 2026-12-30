include!("linked_inputs.rs");

pub struct GraphFiles {
    role_configs: Option<Arc<RoleConfigs>>,
    pub(crate) linked_inputs: Option<std::sync::Arc<LinkedInputs>>,
    all: std::sync::Arc<Vec<PathBuf>>,
    indexable: std::sync::Arc<Vec<PathBuf>>,
    /// 1 if `all[i]` is visible. Kept parallel to `all` so lookup can binary
    /// search paths without cloning them into a second set.
    visible: Vec<u8>,
    canonical_visible: CanonicalVisible,
    /// Resolver visibility is normalized and canonicalized at most once per
    /// graph universe, then shared by scoped resolver facades.
    scoped_visible: std::sync::OnceLock<std::sync::Arc<crate::fx::PathSet>>,
    /// Runtime resource candidates exclude ignored files and explicit-only roots.
    resource_candidates: std::sync::Arc<Vec<PathBuf>>,
    skipped: SkippedFiles,
}

impl GraphFiles {
    pub fn discover(root: &Path) -> Self {
        // Keep one discovery for the import and resource universes. Visible
        // untracked files participate in both, as an untracked fixture case is
        // ordinary new work; only ignored files stay out of resource edges.
        let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(root);
        let all = crate::codebase::ts_source::discover_files_from_visible(
            root,
            &[],
            &snapshot.paths_for(root),
        );
        Self::from_files_with_resource_candidates(
            all,
            // Resource candidates are deliberately derived before source
            // discovery filters `fixtures`, `dist`, and similar directories.
            // They are runtime inputs, not files to parse or resolve imports
            // from, and remain subject to resource-target safety checks.
            snapshot.paths_for(root).as_ref().clone(),
        )
    }

    #[doc(hidden)]
    pub fn from_files_for_rules(all: Vec<PathBuf>) -> Self {
        Self::from_files(all)
    }

    #[doc(hidden)]
    pub fn from_files(all: Vec<PathBuf>) -> Self {
        let resource_candidates = all.clone();
        Self::from_files_with_resource_candidates_excluding_indexable(
            all,
            resource_candidates,
            &HashSet::new(),
        )
    }

    /// Construct a graph universe with an explicit resource-candidate subset.
    /// Callers that already hold a `VisiblePathSnapshot` must use this rather
    /// than rediscovering the inventory.
    pub(crate) fn from_files_with_resource_candidates(
        all: Vec<PathBuf>,
        resource_candidates: Vec<PathBuf>,
    ) -> Self {
        Self::from_files_with_resource_candidates_excluding_indexable(
            all,
            resource_candidates,
            &HashSet::new(),
        )
    }

    pub fn from_files_with_resource_candidates_excluding_indexable(
        mut all: Vec<PathBuf>,
        mut resource_candidates: Vec<PathBuf>,
        excluded_indexable: &HashSet<PathBuf>,
    ) -> Self {
        crate::codebase::ts_source::sort_os_str_paths(&mut all);
        all.dedup();
        let visible = vec![1u8; all.len()];
        crate::codebase::ts_source::sort_os_str_paths(&mut resource_candidates);
        resource_candidates.dedup();
        let indexable: Vec<PathBuf> = all
            .iter()
            .filter(|path| is_indexable(path) && !excluded_indexable.contains(*path))
            .cloned()
            .collect();
        let all = std::sync::Arc::new(all);
        let resource_candidates = if resource_candidates.as_slice() == all.as_slice() {
            std::sync::Arc::clone(&all)
        } else {
            std::sync::Arc::new(resource_candidates)
        };
        Self {
            all,
            indexable: std::sync::Arc::new(indexable),
            visible,
            linked_inputs: None,
            canonical_visible: CanonicalVisible::empty(),
            role_configs: None,
            scoped_visible: std::sync::OnceLock::new(),
            resource_candidates,
            skipped: SkippedFiles::default(),
        }
    }

    pub(crate) fn universe_identity(&self) -> &std::sync::Arc<()> {
        self.canonical_visible.universe()
    }

    /// Exact universe equality for the one sibling-scope cache sharing check.
    pub(crate) fn same_universe_content(&self, other: &Self) -> bool {
        self.linked_inputs == other.linked_inputs
            && self.all.as_slice() == other.all.as_slice()
            && self.visible == other.visible
            && self.indexable.as_slice() == other.indexable.as_slice()
            && self.resource_candidates.as_slice() == other.resource_candidates.as_slice()
    }

    /// Join a cache-sharing cohort only after `same_universe_content` proves
    /// the universes equal. A later mutation mints a fresh identity again.
    pub(crate) fn share_universe_identity_from(&mut self, other: &Self) {
        self.canonical_visible
            .share_universe(other.canonical_visible.universe());
    }

    #[doc(hidden)]
    pub fn import_sources(
        &self,
        facts: Option<&dyn TsFactLookup>,
    ) -> std::borrow::Cow<'_, [PathBuf]> {
        let mut paths = std::borrow::Cow::Borrowed(self.indexable());
        if let Some(facts) = facts {
            for path in self.all() {
                if crate::codebase::ts_source::facts::collect::components::is_component(path)
                    && facts.get_ts_facts(path).is_some()
                {
                    paths.to_mut().push(path.clone());
                }
            }
        }
        paths
    }

    pub(crate) fn angular_resource_targets<'a>(
        &'a self,
        component: &'a Path,
        resources: &'a [String],
    ) -> impl Iterator<Item = (&'a str, Option<&'a Path>)> {
        let parent = component.parent();
        resources.iter().filter_map(move |relative| {
            let parent = parent?;
            let target = crate::codebase::ts_resolver::normalize_path(&parent.join(relative));
            Some((relative.as_str(), self.visible_path(&target)))
        })
    }

    pub(crate) fn missing_angular_resource_message(relative: &str) -> String {
        format!("Angular resource target is missing or not visible: {relative}")
    }

    pub fn indexable(&self) -> &[PathBuf] {
        &self.indexable
    }

    pub fn all(&self) -> &[PathBuf] {
        &self.all
    }

    pub(crate) fn all_shared(&self) -> std::sync::Arc<Vec<PathBuf>> {
        std::sync::Arc::clone(&self.all)
    }

    pub(crate) fn resource_candidates(&self) -> &[PathBuf] {
        &self.resource_candidates
    }

    /// Build a new universe from a subset of currently visible paths.
    pub(crate) fn visible_subset(&self, mut paths: Vec<PathBuf>) -> Self {
        crate::codebase::ts_source::sort_os_str_paths(&mut paths);
        paths.dedup();
        let resource_candidates = self
            .resource_candidates
            .iter()
            .filter(|path| {
                paths
                    .binary_search_by(|candidate| {
                        crate::codebase::ts_source::cmp_os_str_paths(candidate, path)
                    })
                    .is_ok()
            })
            .cloned()
            .collect();
        let mut subset = Self::from_files_with_resource_candidates(paths, resource_candidates);
        subset.role_configs.clone_from(&self.role_configs);
        subset.linked_inputs = self.linked_inputs.clone();
        subset.skipped.root = self.skipped.root.clone();
        subset.skipped.source = self.skipped.source.clone();
        subset.skipped.candidate_dir_mask = self.skipped.candidate_dir_mask;
        subset.skipped.withheld_build_output_mask = self.skipped.withheld_build_output_mask;
        subset.skipped.emitted = self.skipped.emitted.clone();
        subset
    }
}
