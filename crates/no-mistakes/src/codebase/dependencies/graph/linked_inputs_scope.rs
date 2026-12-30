impl LinkedInputs {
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
            .is_some_and(|l| !l.directory_links.is_empty())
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
