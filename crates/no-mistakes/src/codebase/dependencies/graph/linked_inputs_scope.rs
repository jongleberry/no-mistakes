impl LinkedInputs {
    pub(crate) fn has_directory_links(&self) -> bool {
        !self.directory_links.is_empty()
            && self
                .links
                .keys()
                .any(|link| self.directory_links.contains(link))
    }

    pub(crate) fn sorted_directory_links(&self) -> Vec<(&Path, &Path)> {
        let mut directories: Vec<_> = self
            .links
            .iter()
            .filter(|(link, _)| self.directory_links.contains(*link))
            .map(|(link, target)| (link.as_path(), target.as_path()))
            .collect();
        directories.sort_unstable();
        directories
    }

    pub(crate) fn collect_visible_aliases(
        &self,
        visible_paths: &[PathBuf],
        mut on_resolve: impl FnMut(),
    ) -> Vec<no_mistakes_ts_analysis::source_access::LinkedDirectoryAlias> {
        let directories = self.sorted_directory_links();
        if directories.is_empty() {
            return Vec::new();
        }
        let mut targets: Vec<&Path> = directories.iter().map(|(_, target)| *target).collect();
        targets.sort_unstable();
        targets.dedup();
        let mut aliases = Vec::new();
        for path in visible_paths {
            if !targets.iter().any(|target| path.starts_with(target)) {
                continue;
            }
            on_resolve();
            let target = crate::codebase::ts_resolver::normalize_path(path);
            for alias in self.directory_aliases(&target) {
                let mut followed = Vec::new();
                self.project_walk(&alias, false, |link| followed.push(link.to_owned()));
                followed.sort();
                followed.dedup();
                if !followed.is_empty() {
                    aliases.push(
                        no_mistakes_ts_analysis::source_access::LinkedDirectoryAlias {
                            target: target.clone(),
                            alias: crate::codebase::ts_resolver::normalize_path(&alias),
                            followed,
                        },
                    );
                }
            }
        }
        aliases
    }

    pub(crate) fn descendant_targets(&self, path: &Path) -> Vec<PathBuf> {
        if self.links.contains_key(path) {
            return Vec::new();
        }
        self.project_targets(path)
    }

    pub(crate) fn directory_aliases(&self, path: &Path) -> Vec<PathBuf> {
        let has_target = !self.directory_links.is_empty()
            && self
                .links
                .iter()
                .any(|(l, t)| self.directory_links.contains(l) && path.starts_with(t));
        if !has_target {
            return Vec::new();
        }
        let directories = self.sorted_directory_links();
        let classifier_segment = |below: &Path| {
            below
                .components()
                .find_map(|part| match part.as_os_str().to_str() {
                    Some("testdata") => Some("testdata"),
                    Some("fixtures") => Some("fixtures"),
                    Some("test-cases") => Some("test-cases"),
                    Some("src") => Some("src"),
                    _ => None,
                })
        };
        let mut queue = std::collections::VecDeque::from([path.to_path_buf()]);
        let mut visited = crate::fx::fx_set();
        let mut aliases = Vec::new();
        while let Some(current) = queue.pop_front() {
            for &(link, target) in &directories {
                let Ok(rest) = current.strip_prefix(target) else {
                    continue;
                };
                let alias = link.join(rest);
                if crate::codebase::ts_source::is_under_configured_skip_directories(
                    &self.root, &alias, &self.skip,
                ) {
                    continue;
                }
                if !self.project_targets(&alias).iter().any(|t| t == path) {
                    continue;
                }
                let state = (link, classifier_segment(rest));
                if visited.insert(state) {
                    aliases.push(alias.clone());
                    queue.push_back(alias);
                }
            }
        }
        aliases.sort();
        aliases.dedup();
        aliases
    }

    fn append_tsconfig_link_edges(
        edge_inputs: &GraphEdgeBuildInputs<'_>,
        parsed_imports: &ParsedImports<'_>,
        edges: &mut Vec<Edge>,
    ) {
        let Some(catalog) = edge_inputs.tsconfig_catalog.filter(|c| c.has_linked_configs()) else {
            return;
        };
        if !edge_inputs
            .graph_files
            .linked_inputs
            .as_ref()
            .is_some_and(|l| l.has_directory_links())
        {
            return;
        }
        for (path, _, _) in parsed_imports {
            for link in catalog.linked_dirs_for(path) {
                edges.push((
                    NodeId::file_in(&edge_inputs.interner, *path),
                    NodeId::file_in(&edge_inputs.interner, &link),
                    EdgeKind::Import,
                ));
            }
        }
    }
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
