type ManualLinkLookup<'a> = &'a dyn Fn(&Path) -> Option<PathBuf>;

impl LinkedInputs {
    // Manual aliases belong exclusively to the planner. In particular pnpm
    // can link a package through node_modules back to an in-root source.
    #[doc(hidden)]
    pub fn prepare(
        sources: &crate::codebase::ts_source::SourceStore,
        root: &Path,
        skip: &[String],
        manual: Option<ManualLinkLookup<'_>>,
    ) -> Option<Arc<Self>> {
        let inventory = sources.inventory();
        if !inventory.has_symlinks {
            return None;
        }
        let cache = match manual {
            Some(_) => &sources.plan_links,
            None => &sources.query_links,
        };
        let inputs = cache.get_or_init(|| {
            let physical = root.canonicalize().unwrap_or_else(|_| root.to_owned());
            let mut links = crate::fx::fx_map();
            let directory_links: crate::fx::PathSet =
                inventory.non_file_path_entry_paths().into_iter().collect();
            for link in inventory.symlink_paths() {
                let filter = manual.is_none() && directory_links.contains(link);
                if let Some(relative) = link_destination(link, &physical, manual, filter) {
                    // Use the inventory's spelling even when --root traverses a link.
                    let target = no_mistakes_invocation::RepoPath::resolve_native_path(root, &relative);
                    links.insert(link.to_path_buf(), target);
                }
            }
            Arc::new(Self {
                root: root.to_path_buf(),
                directory_links,
                links,
                skip: skip.to_vec(),
            })
        });
        (!inputs.links.is_empty()).then(|| inputs.clone())
    }
}

fn link_destination(
    link: &Path,
    physical: &Path,
    manual: Option<ManualLinkLookup<'_>>,
    exclude_installed: bool,
) -> Option<PathBuf> {
    let raw = std::cell::OnceCell::new();
    let written = || raw.get_or_init(|| std::fs::read_link(link).ok()).as_deref();
    if exclude_installed && written().is_some_and(in_node_modules) {
        return None;
    }
    let target = manual
        .and_then(|lookup| lookup(link))
        .or_else(|| link.canonicalize().ok())
        .or_else(|| resolve_dangling_link(link, written()?.to_owned()))?;
    let relative = target.strip_prefix(physical).ok()?;
    (!exclude_installed || !in_node_modules(relative)).then(|| relative.to_owned())
}

fn in_node_modules(path: &Path) -> bool {
    path.iter().any(|part| part == "node_modules")
}

fn resolve_dangling_link(link: &Path, raw: PathBuf) -> Option<PathBuf> {
    let joined = if raw.is_absolute() {
        raw
    } else {
        link.parent()?.join(raw)
    };
    // Let the OS follow links before interpreting parent components.
    let ancestor = joined.ancestors().find(|p| p.exists())?;
    let rest = joined.strip_prefix(ancestor).ok()?;
    Some(crate::codebase::ts_resolver::normalize_path(
        &ancestor.canonicalize().ok()?.join(rest),
    ))
}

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

impl GraphFiles {
    fn prepare_import_scope(
        &self,
        overlay: Option<&dyn VisiblePathLookup>,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Arc<dyn VisiblePathLookup> {
        if let Some(overlay) = overlay {
            return session.normalized_visible(overlay);
        }
        // Only the ordinary inventory can rule out canonical aliases here.
        // Link projections and overlays have different resolver membership.
        let ordinary = self.ordinary();
        let prepared = session.normalized_visible(ordinary);
        ordinary
            .scoped_visible
            .get_or_init(|| Arc::clone(prepared.paths_arc()));
        prepared
    }
}
