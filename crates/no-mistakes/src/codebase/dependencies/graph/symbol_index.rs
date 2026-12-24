/// Public importer row. Interned as `Arc<Path>` / `Arc<str>` so clones stay
/// pointer-sized; convert to `PathBuf` / `String` at output boundaries.
pub type ImporterRecord = (Arc<Path>, Arc<str>, bool);

/// Index mapping (source_file, exported_symbol) → list of files importing that symbol.
pub struct SymbolIndex {
    sources: FxHashMap<Arc<Path>, SourceIndex>,
    /// Files whose `import.meta.glob` call could not be fully evaluated, so
    /// its matches are unknown and reverse results may omit them.
    unresolved_glob_loaders: Vec<Arc<Path>>,
}

struct SourceIndex {
    by_symbol: FxHashMap<Arc<str>, Vec<ImporterRecord>>,
    file_importers: Vec<Arc<Path>>,
    readers: Vec<ModuleReader>,
    barrel_exports: FxHashSet<Arc<str>>,
}

pub(crate) struct SymbolIndexWorkspaceProjections<'a> {
    pub workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    pub created_require: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
}

impl SymbolIndex {
    pub fn build(symbols_by_file: &HashMap<PathBuf, Vec<(PathBuf, String, String, bool)>>) -> Self {
        let mut intern = SymbolIndexInterner::default();
        let mut source_buckets = crate::fx::fx_map_with_capacity(symbols_by_file.len());

        for (importer, imports) in symbols_by_file {
            let importer = intern.path(importer);
            for (source, imported_name, local_name, is_reexport) in imports {
                insert_source_bucket_entry(
                    &mut source_buckets,
                    intern.path(source),
                    intern.string(imported_name),
                    (importer.clone(), intern.string(local_name), *is_reexport),
                    imports.len(),
                );
            }
        }

        Self::from_source_buckets_and_globs(source_buckets, Vec::new())
    }

    /// Build a symbol import index for every indexable file under `root`.
    ///
    /// This is the companion index required by `DepGraph::dependents_of_symbol`
    /// for `file#exportName` queries.
    pub fn build_from_root(root: &Path, tsconfig: &TsConfig) -> Result<Self> {
        let graph_files = GraphFiles::discover(root);
        Ok(Self::build_from_files(root, tsconfig, &graph_files))
    }

    pub(crate) fn build_from_files(
        root: &Path,
        tsconfig: &TsConfig,
        graph_files: &GraphFiles,
    ) -> Self {
        let plan = TsFactPlan {
            module_reads: true,
            ..TsFactPlan::imports_and_symbols()
        };
        let facts = collect_ts_facts(graph_files.indexable(), plan);
        Self::build_from_facts(root, tsconfig, graph_files, &facts)
    }

    pub(crate) fn build_from_facts(
        root: &Path,
        tsconfig: &TsConfig,
        graph_files: &GraphFiles,
        facts: &TsFactMap,
    ) -> Self {
        let session =
            crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
        Self::build_from_facts_with_session(root, tsconfig, graph_files, facts, &session)
    }

    pub(crate) fn build_from_facts_workspace_resolution_cache_and_session(
        root: &Path,
        tsconfig: &TsConfig,
        tsconfig_catalog: Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
        graph_files: &GraphFiles,
        facts: &dyn TsFactLookup,
        workspaces: SymbolIndexWorkspaceProjections<'_>,
        import_resolution_cache: Option<&crate::codebase::ts_resolver::ImportResolutionCache>,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Self {
        let resolver = crate::codebase::ts_resolver::ProjectImportResolver::new(
            tsconfig,
            tsconfig_catalog,
            graph_files,
            import_resolution_cache,
            session,
        );
        session.record_work("symbol_index.builds", 1);
        Self::build_index(
            root,
            tsconfig,
            tsconfig_catalog,
            &resolver,
            graph_files,
            facts,
            workspaces.workspace,
            workspaces.created_require,
        )
    }

    pub(crate) fn build_from_facts_with_session(
        root: &Path,
        tsconfig: &TsConfig,
        graph_files: &GraphFiles,
        facts: &TsFactMap,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Self {
        let dataset = crate::codebase::analysis_dataset::AnalysisDataset::new_observed(
            root,
            session.observer().cloned(),
        );
        let workspace = dataset.workspace();
        Self::build_from_facts_workspace_resolution_cache_and_session(
            root,
            tsconfig,
            None,
            graph_files,
            facts,
            SymbolIndexWorkspaceProjections {
                workspace: &workspace,
                created_require: &workspace,
            },
            None,
            session,
        )
    }

    /// Files whose `import.meta.glob` matches cannot be proven; their targets
    /// are unknown, so reverse results may omit real importers.
    pub(crate) fn unresolved_glob_loaders(&self) -> &[Arc<Path>] {
        &self.unresolved_glob_loaders
    }

    pub fn importers_of(&self, source: &Path, symbol: &str) -> Option<&Vec<ImporterRecord>> {
        self.sources.get(source)?.by_symbol.get(symbol)
    }

    /// A file-only load does not demonstrate use of a barrel's exports.
    pub(crate) fn symbol_importing_files(&self, source: &Path) -> impl Iterator<Item = &Path> {
        self.sources
            .get(source)
            .into_iter()
            .flat_map(|index| index.by_symbol.values())
            .flatten()
            .map(|(path, _, _)| path.as_ref())
    }
}
