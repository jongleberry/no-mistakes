/// Directory links have no children in discovery. Match a resolver probe by
/// consuming its components once, even if several links point back to root.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LinkedInputs {
    pub(crate) root: PathBuf,
    pub(crate) links: std::collections::HashMap<PathBuf, PathBuf>,
    pub(crate) directory_links: std::collections::HashSet<PathBuf>,
    pub(crate) skip: Vec<String>,
}

impl LinkedInputs {
    // Go imports and directory reads name a folder. Resolve that prefix first,
    // then intersect its children with the consumer's prepared inventory.
    pub(crate) fn project(&self, path: &Path) -> Option<PathBuf> {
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
        Some(target)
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

impl LinkedInputs {
    // Both Terraform module calls and output references use the projected
    // directory as the key into the configured module inventory.
    fn project_module_sources(&self, facts: &mut TerraformFactMap) {
        let blocks = facts.files.values_mut().flat_map(|file| &mut file.blocks);
        let dirs = blocks.filter_map(|block| block.module_source_dir.as_mut());
        for path in dirs.chain(facts.module_sources.values_mut()) {
            if let Some(target) = self.project(path) {
                *path = target;
            }
        }
    }

    // Keep the original call site and key for diagnostics. Only the lookup
    // changes, and expansion still runs against the safe candidate list.
    fn resource(&self, key: &ResourceResolutionKey) -> Option<ResourceResolutionKey> {
        use ResourceResolutionKey as Key;
        match key {
            Key::Exact(path) => self.descendant(path).map(Key::Exact),
            Key::Directory(path) => self.project(path).map(Key::Directory),
            Key::Glob { cwd, pattern } => {
                let prefix = literal_directory(pattern);
                let dir = crate::codebase::ts_resolver::normalize_path(&cwd.join(prefix));
                Some(Key::Glob {
                    cwd: self.project(&dir)?,
                    pattern: pattern[prefix.len()..].to_string(),
                })
            }
            Key::Emitted(paths) => {
                let mut places = paths.clone();
                for place in &mut places {
                    if let Some(target) = self.descendant(place) {
                        *place = target;
                    }
                }
                Some(Key::Emitted(places))
            }
            Key::HtmlBundle(path) => self.descendant(path).map(Key::HtmlBundle),
        }
    }
}

impl LinkedInputs {
    // File links retain their own inventory nodes.
    pub(crate) fn descendant(&self, path: &Path) -> Option<PathBuf> {
        if self.links.contains_key(path) { return None; }
        self.project(path)
    }

    // Visit each prepared directory link once. Never feed a spelling back
    // into the iterator, even when several links target the repository root.
    pub(crate) fn spellings<'a>(&'a self, path: &'a Path) -> impl Iterator<Item = PathBuf> + 'a {
        self.links.iter().filter_map(move |(link, target)| {
            if !self.directory_links.contains(link) { return None; }
            let alias = link.join(path.strip_prefix(target).ok()?);
            (self.project(&alias).as_deref() == Some(path)).then_some(alias)
        })
    }
}
