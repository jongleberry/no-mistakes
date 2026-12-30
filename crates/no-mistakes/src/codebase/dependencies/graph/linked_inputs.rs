/// Directory links have no children in discovery. Match a resolver probe by
/// consuming its components once, even if several links point back to root.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LinkedInputs {
    pub(crate) root: PathBuf,
    pub(crate) links: crate::fx::FxHashMap<PathBuf, PathBuf>,
    pub(crate) directory_links: crate::fx::PathSet,
    pub(crate) skip: Vec<String>,
}

impl LinkedInputs {
    // A skipped destination can leave only the written path in the inventory.
    // Keep it alongside projected candidates until the consumer checks visibility.
    fn candidates(path: PathBuf, targets: Vec<PathBuf>) -> Vec<PathBuf> {
        let mut paths = vec![path];
        paths.extend(targets);
        paths
    }

    fn file_candidates(path: PathBuf, links: Option<&Self>) -> Vec<PathBuf> {
        let targets = links.map(|links| links.descendant_targets(&path)).unwrap_or_default();
        Self::candidates(path, targets)
    }

    // Go imports and directory reads name a folder. Resolve that prefix first,
    // then intersect its children with the consumer's prepared inventory.
    pub(crate) fn project(&self, path: &Path) -> Option<PathBuf> {
        self.project_targets(path).pop()
    }

    pub(crate) fn project_targets(&self, path: &Path) -> Vec<PathBuf> {
        self.project_walk(path, false, |_| {})
    }

    // A probe can cross links on the way to a missing, hidden or excluded
    // file. Only retain those links when the reader accepts a destination.
    fn matched_projection(
        &self,
        path: &Path,
        mut accepts: impl FnMut(&Path) -> bool,
    ) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let mut followed = Vec::new();
        let mut files = self.project_walk(path, false, |link| followed.push(link.to_owned()));
        files.retain(|file| accepts(file));
        if files.is_empty() {
            followed.clear();
        }
        (files, followed)
    }

    pub(crate) fn route_root_targets(&self, path: &Path) -> Vec<PathBuf> {
        self.project_walk(path, true, |_| {})
    }

    pub(crate) fn project_walk<'a>(
        &'a self,
        path: &Path,
        include_final_dir_link: bool,
        mut followed: impl FnMut(&'a Path),
    ) -> Vec<PathBuf> {
        let Some(link) = path.ancestors().find(|p| self.links.contains_key(*p)) else {
            return Vec::new();
        };
        if crate::codebase::ts_source::is_under_configured_skip_directories(
            &self.root, path, &self.skip,
        ) {
            return Vec::new();
        }
        let Ok(rest) = path.strip_prefix(link) else {
            return Vec::new();
        };
        if let Some(dir) = self.directory_links.get(link) {
            followed(dir);
        }
        let mut target = self.links[link].clone();
        let mut out = Vec::new();
        let mut parts = rest.iter().peekable();
        while let Some(part) = parts.next() {
            target.push(part);
            if let Some(next) = self.links.get(&target) {
                if let Some(dir) = self.directory_links.get(&target) {
                    followed(dir);
                }
                let keep_dir = include_final_dir_link && parts.peek().is_none();
                if (keep_dir || !self.directory_links.contains(&target)) && !out.contains(&target) {
                    out.push(target.clone());
                }
                target.clone_from(next);
            }
        }
        if !out.contains(&target) {
            out.push(target);
        }
        out
    }
}

pub(crate) struct LinkedVisible {
    pub(crate) ordinary: Arc<dyn VisiblePathLookup>,
    pub(crate) inputs: Arc<LinkedInputs>,
}

impl VisiblePathLookup for LinkedVisible {
    fn contains_visible(&self, path: &Path) -> bool {
        // A directory link is inventoried, but accepting it as a file
        // would prevent the resolver from trying its index module.
        if self.inputs.directory_links.contains(path) {
            return false;
        }
        self.ordinary.contains_visible(path)
            || self
                .inputs
                .project(path)
                .is_some_and(|target| self.ordinary.contains_visible(&target))
    }

    fn visible_len(&self) -> usize {
        self.ordinary.visible_len()
    }

    fn visible_cache_key(&self) -> Vec<PathBuf> {
        self.ordinary.visible_cache_key()
    }
}

impl GraphFiles {
    fn import_resolver<'a>(
        &self,
        tsconfig: &'a TsConfig,
        catalog: Option<&'a TsConfigCatalog>,
        visible: &'a dyn VisiblePathLookup,
        cache: Option<&'a ImportResolutionCache>,
        session: &'a crate::codebase::analysis_session::AnalysisSession,
    ) -> ProjectImportResolver<'a> {
        let Some(inputs) = self.linked_inputs.as_ref().filter(|i| !i.directory_links.is_empty()) else {
            return ProjectImportResolver::new(tsconfig, catalog, visible, cache, session);
        };
        let lookup = LinkedVisible {
            ordinary: session.normalized_visible(visible),
            inputs: Arc::clone(inputs),
        };
        // Exact-path caches cannot distinguish different link projections.
        ProjectImportResolver::new_with_prepared_visible(
            tsconfig,
            catalog,
            Arc::new(lookup),
            None,
            session,
        )
    }
}

include!("linked_inputs_resource.rs");

mod linked_patterns;
pub(crate) use linked_patterns::LinkedPatterns;
