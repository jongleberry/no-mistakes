/// Directory links have no children in discovery. Match a resolver probe by
/// consuming its components once, even if several links point back to root.
#[derive(PartialEq, Eq)]
pub(crate) struct LinkedInputs {
    pub(crate) root: PathBuf,
    pub(crate) links: std::collections::HashMap<PathBuf, PathBuf>,
    pub(crate) changed: std::collections::HashSet<PathBuf>,
    pub(crate) skip: Vec<String>,
}

impl LinkedInputs {
    fn target(&self, path: &Path) -> Option<PathBuf> {
        let link = path.ancestors().find(|p| self.links.contains_key(*p))?;
        if crate::codebase::ts_source::is_under_configured_skip_directories(
            &self.root, path, &self.skip,
        ) {
            return None;
        }
        let mut target = self.links[link].clone();
        for part in path.strip_prefix(link).ok()? {
            target.push(part);
            if let Some(next) = self.links.get(&target) {
                target.clone_from(next);
            }
        }
        self.changed.contains(&target).then_some(target)
    }
}

struct LinkedVisible {
    ordinary: Arc<dyn VisiblePathLookup>,
    inputs: Arc<LinkedInputs>,
}

impl VisiblePathLookup for LinkedVisible {
    fn contains_visible(&self, path: &Path) -> bool {
        self.ordinary.contains_visible(path)
            || self
                .inputs
                .target(path)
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
        let Some(inputs) = &self.linked_inputs else {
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
