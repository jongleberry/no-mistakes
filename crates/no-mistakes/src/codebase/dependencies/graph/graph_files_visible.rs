impl GraphFiles {
    pub(crate) fn universe_identity(&self) -> &std::sync::Arc<()> {
        self.canonical_visible.universe()
    }

    /// Join a cache-sharing cohort only after `same_universe_content` proves
    /// the universes equal. A later mutation mints a fresh identity again.
    pub(crate) fn share_universe_identity_from(&mut self, other: &Self) {
        self.canonical_visible
            .share_universe(other.canonical_visible.universe());
    }

    /// Add one existing, explicitly requested file to the request graph.
    ///
    /// This grants authority only to the root target itself. Imports still
    /// resolve against visible paths, so ignored transitive files remain excluded.
    #[doc(hidden)]
    pub fn add_explicit_root(&mut self, path: &Path) -> bool {
        let path = crate::codebase::ts_resolver::normalize_path(path);
        if !path.is_file() {
            return false;
        }
        // An explicit root is an ordinary file, so admission starts over.
        if self.skipped.tiered {
            let ordinary = self.ordinary();
            if ordinary.contains_visible(&path)
                && (!is_indexable(&path) || ordinary.indexable.contains(&path))
            {
                return false;
            }
            let restored = ordinary.unadmitted_copy();
            *self = restored;
        }
        let mut changed = false;
        match self.all.binary_search_by(|candidate| {
            crate::codebase::ts_source::cmp_os_str_paths(candidate, &path)
        }) {
            Ok(index) => {
                if self.visible.get(index).copied() != Some(1) {
                    self.visible[index] = 1;
                    changed = true;
                }
            }
            Err(index) => {
                std::sync::Arc::make_mut(&mut self.all).insert(index, path.clone());
                self.visible.insert(index, 1);
                if let Ok(canonical) = path.canonicalize() {
                    self.canonical_visible.insert_if_built(
                        crate::codebase::ts_resolver::normalize_path(&canonical),
                        path.clone(),
                    );
                }
                changed = true;
            }
        }
        // A demand plan may leave an unrequested runner config visible for import resolution
        // while excluding it from eager graph parsing. An explicit query restores that ordinary
        // source file to the indexable universe even though it was already visible.
        if is_indexable(&path) && !self.indexable.contains(&path) {
            let indexable = std::sync::Arc::make_mut(&mut self.indexable);
            indexable.push(path);
            crate::codebase::ts_source::sort_os_str_paths(indexable);
            changed = true;
        }
        if changed {
            self.canonical_visible.bump_universe();
            self.scoped_visible.take();
            self.forget_skipped_resolution();
        }
        changed
    }

    pub fn contains_visible(&self, path: &Path) -> bool {
        self.visible_index(path).is_some()
    }

    fn visible_index(&self, path: &Path) -> Option<usize> {
        self.all
            .binary_search_by(|candidate| {
                crate::codebase::ts_source::cmp_os_str_paths(candidate, path)
            })
            .ok()
            .filter(|&index| self.visible.get(index).copied() == Some(1))
    }

    #[doc(hidden)]
    pub fn visible_path_for_rules(&self, path: &Path) -> Option<&Path> {
        self.visible_path(path)
    }

    #[doc(hidden)]
    pub fn visible_path(&self, path: &Path) -> Option<&Path> {
        if let Some(index) = self.visible_index(path) {
            return Some(self.all[index].as_path());
        }
        let canonical = crate::codebase::ts_resolver::normalize_path(&path.canonicalize().ok()?);
        if let Some(index) = self.visible_index(&canonical) {
            return Some(self.all[index].as_path());
        }
        if self.scoped_visible.get().is_some_and(|set| !set.contains(&canonical)) {
            return None;
        }
        let original = self
            .canonical_visible
            .get(&self.all, &self.visible, &canonical)?;
        self.visible_index(&original)
            .map(|index| self.all[index].as_path())
    }

    pub(crate) fn visible_paths(&self, path: &Path) -> Vec<&Path> {
        let mut out = Vec::new();
        if let Some(links) = &self.linked_inputs {
            for target in links.descendant_targets(path) {
                if let Some(index) = self.visible_index(&target) {
                    let visible = self.all[index].as_path();
                    if !out.contains(&visible) {
                        out.push(visible);
                    }
                }
            }
        }
        if let Some(visible) = self.visible_path(path) {
            if !out.contains(&visible) {
                out.push(visible);
            }
        }
        out
    }

    pub fn iter_visible(&self) -> impl Iterator<Item = &PathBuf> {
        self.all
            .iter()
            .zip(self.visible.iter())
            .filter(|(_, flag)| **flag == 1)
            .map(|(path, _)| path)
    }

    pub fn visible_len(&self) -> usize {
        self.visible.iter().filter(|flag| **flag == 1).count()
    }

    /// Already-normalized visible paths as a membership set.
    pub fn visible_path_set(&self) -> crate::fx::PathSet {
        self.iter_visible().cloned().collect()
    }
}

impl crate::codebase::ts_resolver::VisiblePathLookup for GraphFiles {
    fn contains_visible(&self, path: &Path) -> bool {
        // Exact membership only. Canonical remapping belongs in `visible_path`;
        // resolver probes must not canonicalize every miss the way HashSet did not.
        GraphFiles::contains_visible(self, path)
    }

    fn visit_visible(&self, visit: &mut dyn FnMut(&Path)) {
        for path in self.iter_visible() {
            visit(path);
        }
    }

    fn visible_cache_key(&self) -> Vec<PathBuf> {
        self.iter_visible().cloned().collect()
    }

    fn normalized_visible(&self) -> std::sync::Arc<crate::fx::PathSet> {
        std::sync::Arc::clone(self.scoped_visible.get_or_init(|| {
            std::sync::Arc::new(crate::codebase::ts_resolver::normalized_visible_path_set(
                self.iter_visible().cloned(),
            ))
        }))
    }

    fn visible_len(&self) -> usize {
        GraphFiles::visible_len(self)
    }

    fn visible_alias(&self, path: &Path) -> Option<PathBuf> {
        GraphFiles::visible_path(self, path).map(Path::to_path_buf)
    }
}

/// The paths in byte-ordered `paths` whose text begins with `prefix`. That is
/// everything at or below a directory, and siblings such as `prefix-other`.
fn paths_with_prefix<'a>(paths: &'a [PathBuf], prefix: &Path) -> &'a [PathBuf] {
    let prefix = prefix.as_os_str();
    let paths = &paths[paths.partition_point(|path| path.as_os_str() < prefix)..];
    let prefix = prefix.as_encoded_bytes();
    let end = paths.partition_point(|path| {
        path.as_os_str().as_encoded_bytes().starts_with(prefix)
    });
    &paths[..end]
}

include!("skipped_visible.rs");
include!("skipped_prefilter_paths.rs");
include!("skipped_prefilter.rs");
include!("skipped_state.rs");
include!("skipped_build_output.rs");
include!("skipped_resolver.rs");
mod skipped_imports;
#[doc(hidden)]
pub use skipped_imports::SkippedImportProbe;
