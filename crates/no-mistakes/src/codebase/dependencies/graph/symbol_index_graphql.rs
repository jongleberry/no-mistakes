impl SourceIndex {
    fn empty() -> Self {
        Self {
            by_symbol: fx_map(),
            file_importers: Vec::new(),
            readers: Vec::new(),
            barrel_exports: fx_set(),
        }
    }
}

impl SymbolIndex {
    /// Project loader-owned GraphQL document imports into the reverse file
    /// catalog. Canonical graph construction seeds these documents from load
    /// edges; the reverse index has the same seeds as target keys after import
    /// projection.
    fn add_graphql_file_importers(
        &mut self,
        inputs: &GlobMatchInputs<'_>,
        resolver: &dyn ImportResolution,
        workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) {
        let Some(sources) = session.existing_sources_for(inputs.root) else {
            return;
        };
        let mut pending: Vec<PathBuf> = self
            .sources
            .keys()
            .filter(|path| is_graphql_document(path))
            .map(|path| path.as_ref().to_path_buf())
            .collect();
        pending.sort_unstable();
        pending.dedup();
        let mut visited = fx_set();
        while let Some(path) = pending.pop() {
            if !visited.insert(path.clone()) {
                continue;
            }
            let imports = sources.graphql_imports(&path);
            let (targets, unresolved) = graphql::resolve_imports(
                &imports.specifiers,
                &path,
                inputs.graph_files,
                resolver,
                workspace,
            );
            let mut gaps = imports.gaps.clone();
            gaps.extend(unresolved);
            if !gaps.is_empty() {
                self.graphql_gaps.push((path.clone(), gaps.join("; ")));
            }
            if targets.is_empty() {
                continue;
            }
            let importer = intern_symbol_index_path(&path);
            for target in targets {
                let index = self
                    .sources
                    .entry(intern_symbol_index_path(target))
                    .or_insert_with(SourceIndex::empty);
                if let Err(position) = index
                    .file_importers
                    .binary_search_by(|existing| existing.as_os_str().cmp(importer.as_os_str()))
                {
                    index.file_importers.insert(position, importer.clone());
                }
                if is_graphql_document(target) {
                    pending.push(target.to_owned());
                }
            }
        }
    }
}
