impl LinkedInputs {
    pub(crate) fn has_directory_links(&self) -> bool {
        !self.directory_links.is_empty()
            && self
                .links
                .keys()
                .any(|link| self.directory_links.contains(link))
    }

    pub(crate) fn collect_visible_aliases(
        &self,
        visible_paths: &[PathBuf],
        mut on_resolve: impl FnMut(),
    ) -> Vec<no_mistakes_ts_analysis::source_access::LinkedDirectoryAlias> {
        let directories = self.sorted_directories();
        if directories.is_empty() {
            return Vec::new();
        }
        let mut targets: Vec<&Path> = directories.iter().map(|(_, target)| target.as_path()).collect();
        targets.sort_unstable();
        targets.dedup();
        let mut aliases = Vec::new();
        for path in visible_paths {
            if !targets.iter().any(|target| path.starts_with(target)) {
                continue;
            }
            on_resolve();
            let target = crate::codebase::ts_resolver::normalize_path(path);
            for alias in self.aliases_with(&target, &directories) {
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
