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
    pub(crate) fn resolver_scope(
        self: &Arc<Self>,
        ordinary: Arc<dyn VisiblePathLookup>,
    ) -> Arc<dyn VisiblePathLookup> {
        Arc::new(LinkedResolverScope::new(LinkedVisible {
            ordinary,
            inputs: Arc::clone(self),
        }))
    }

    // A skipped destination can leave only the written path in the inventory.
    // Keep it alongside projected candidates until the consumer checks visibility.
    fn candidates(path: PathBuf, targets: Vec<PathBuf>) -> Vec<PathBuf> {
        let mut paths = vec![path];
        paths.extend(targets);
        paths
    }

    fn file_candidates(path: PathBuf, links: Option<&Self>, mut followed: impl FnMut(&Path)) -> Vec<PathBuf> {
        let targets = links.filter(|links| !links.links.contains_key(&path))
            .map(|links| links.project_walk(&path, false, &mut followed)).unwrap_or_default();
        Self::candidates(path, targets)
    }

    fn import_links(&self, importer: &Path, imp: &ExtractedImport, kind: EdgeKind,
        classification: &crate::codebase::ts_resolver::ImportClassification,
        interner: &PathInterner, edges: &mut Vec<Edge>) {
        let (primary, fallback) = raw_import_candidates(kind, classification, imp);
        let mut record = |path: &Path| {
            self.project_walk(path, false, |link| {
                edges.push((NodeId::file_in(interner, importer), NodeId::file_in(interner, link), kind));
            });
        };
        if let Some(path) = primary.or(fallback) {
            record(path);
        } else if imp.specifier.starts_with("./") || imp.specifier.starts_with("../") {
            if let Some(dir) = importer.parent() {
                record(&crate::codebase::ts_resolver::normalize_path(&dir.join(&imp.specifier)));
            }
        }
        if let Some(path) = classification.additional_runtime_path(imp.kind) {
            record(path);
        }
    }

    // Go imports and directory reads name a folder. Resolve that prefix first,
    // then intersect its children with the consumer's prepared inventory.
    pub(crate) fn project(&self, path: &Path) -> Option<PathBuf> {
        self.project_targets(path).pop()
    }

    pub(crate) fn project_targets(&self, path: &Path) -> Vec<PathBuf> {
        self.project_walk(path, false, |_| {})
    }

    // The reader depends on the traversal even if the destination disappeared.
    fn matched_projection(
        &self,
        path: &Path,
        mut accepts: impl FnMut(&Path) -> bool,
    ) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let mut followed = Vec::new();
        let mut files = self.project_walk(path, false, |link| followed.push(link.to_owned()));
        files.retain(|file| accepts(file));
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
    pub(crate) fn import_links(&self) -> Option<&Arc<LinkedInputs>> {
        self.linked_inputs.as_ref().or(self.query_imports.as_ref())
    }

    fn import_resolver<'a>(
        &self,
        tsconfig: &'a TsConfig,
        catalog: Option<&'a TsConfigCatalog>,
        visible: &'a dyn VisiblePathLookup,
        cache: Option<&'a ImportResolutionCache>,
        session: &'a crate::codebase::analysis_session::AnalysisSession,
    ) -> ProjectImportResolver<'a> {
        let Some(inputs) = self.import_links().filter(|i| !i.directory_links.is_empty()) else {
            return ProjectImportResolver::new(tsconfig, catalog, visible, cache, session);
        };
        // Exact-path caches cannot distinguish different link projections.
        ProjectImportResolver::new_with_prepared_visible(
            tsconfig,
            catalog,
            inputs.resolver_scope(session.normalized_visible(visible)),
            None,
            session,
        )
    }
}

include!("prepare_links.rs");
include!("linked_inputs_resource.rs");

mod linked_patterns;
pub(crate) use linked_patterns::LinkedPatterns;

// A linked projection accepts paths outside its ordinary set. Give the frozen
// pair its own identity so each tsconfig can key its cache without copying and
// sorting the entire inventory, or sharing answers with an unlinked resolver.
struct LinkedResolverScope {
    lookup: LinkedVisible,
    identity: crate::codebase::ts_resolver::VisibleScopeIdentity,
}

impl LinkedResolverScope {
    fn new(lookup: LinkedVisible) -> Self {
        Self {
            lookup,
            identity: Default::default(),
        }
    }
}

impl VisiblePathLookup for LinkedResolverScope {
    fn contains_visible(&self, path: &Path) -> bool {
        self.lookup.contains_visible(path)
    }

    fn visible_len(&self) -> usize {
        self.lookup.visible_len()
    }

    fn visible_cache_key(&self) -> Vec<PathBuf> {
        self.lookup.visible_cache_key()
    }

    fn scope_identity(&self) -> Option<crate::codebase::ts_resolver::VisibleScopeIdentity> {
        Some(self.identity.clone())
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "linked_inputs_tests.rs"]
mod linked_inputs_tests;
