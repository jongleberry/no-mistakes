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
    // Go imports and directory reads name a folder. Resolve that prefix first,
    // then intersect its children with the consumer's prepared inventory.
    pub(crate) fn project(&self, path: &Path) -> Option<PathBuf> {
        self.project_targets(path).pop()
    }

    pub(crate) fn project_targets(&self, path: &Path) -> Vec<PathBuf> {
        self.project_walk(path, false)
    }

    pub(crate) fn route_root_targets(&self, path: &Path) -> Vec<PathBuf> {
        self.project_walk(path, true)
    }

    fn project_walk(&self, path: &Path, include_final_dir_link: bool) -> Vec<PathBuf> {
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
        let mut target = self.links[link].clone();
        let mut out = Vec::new();
        let mut parts = rest.iter().peekable();
        while let Some(part) = parts.next() {
            target.push(part);
            if let Some(next) = self.links.get(&target) {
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
            Key::Directory(path) => self.project(path).map(Key::Directory),
            Key::Glob { cwd, pattern } => {
                let prefix = literal_directory(pattern);
                let dir = crate::codebase::ts_resolver::normalize_path(&cwd.join(prefix));
                Some(Key::Glob {
                    cwd: self.project(&dir)?,
                    pattern: pattern[prefix.len()..].to_string(),
                })
            }
            _ => None,
        }
    }

    fn expand_resource(
        &self,
        key: &ResourceResolutionKey,
        candidates: &[PathBuf],
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Option<Vec<PathBuf>> {
        use ResourceResolutionKey as Key;
        let targets_or = |path: &Path| {
            let found = self.descendant_targets(path);
            if found.is_empty() { vec![path.to_path_buf()] } else { found }
        };
        let sort_dedup = |mut out: Vec<PathBuf>| { out.sort(); out.dedup(); out };
        let linked = match key {
            Key::Glob { .. } if self.directory_links.is_empty() => {
                return expand_resource_key(key, candidates);
            }
            Key::Glob { .. } | Key::Directory(_) => self.resource(key),
            _ => None,
        };
        match key {
            Key::Exact(path) => {
                let out: Vec<_> = targets_or(path).iter()
                    .flat_map(|p| exact_candidate(p, candidates)).cloned().collect();
                Some(sort_dedup(out))
            }
            Key::Emitted(paths) => {
                let out = paths.iter().find_map(|place| {
                    let found: Vec<_> = targets_or(place).iter()
                        .flat_map(|p| emitted_targets(p, candidates)).collect();
                    (!found.is_empty()).then(|| sort_dedup(found))
                });
                Some(out.unwrap_or_default())
            }
            Key::HtmlBundle(page) => {
                let (mut out, mut ok) = (Vec::new(), false);
                for p in targets_or(page) {
                    if let Some(path) = exact_candidate(&p, candidates).first() {
                        if let Some(mut scripts) = html_scripts::targets(path, candidates, session) {
                            ok = true;
                            out.append(&mut scripts);
                        }
                    }
                }
                ok.then(|| sort_dedup(out))
            }
            Key::Glob { .. } | Key::Directory(_) => match linked.as_ref().unwrap_or(key) {
                Key::Glob { cwd, pattern } => glob_targets(candidates, cwd, pattern, Some(self)),
                probe => expand_resource_key(probe, candidates),
            },
        }
    }
}

mod linked_patterns;
pub(crate) use linked_patterns::LinkedPatterns;
