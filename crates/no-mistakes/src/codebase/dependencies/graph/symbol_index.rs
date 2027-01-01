/// Public importer row. Interned as `Arc<Path>` / `Arc<str>` so clones stay
/// pointer-sized; convert to `PathBuf` / `String` at output boundaries.
pub type ImporterRecord = (Arc<Path>, Arc<str>, bool);

/// Unreadable or unresolved JSDoc type import recorded during index build.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct JsdocGap {
    pub(crate) file: PathBuf,
    pub(crate) specifier: Option<String>,
    pub(crate) message: String,
}

/// Index mapping (source_file, exported_symbol) → list of files importing that symbol.
pub struct SymbolIndex {
    pub(crate) graphql_gaps: Vec<(PathBuf, String)>,
    pub(crate) jsdoc_gaps: Vec<JsdocGap>,
    sources: FxHashMap<Arc<Path>, SourceIndex>,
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

        Self::from_source_buckets(source_buckets)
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
        glob_inputs: GlobMatchInputs<'_>,
        facts: &dyn TsFactLookup,
        workspaces: SymbolIndexWorkspaceProjections<'_>,
        import_resolution_cache: Option<&crate::codebase::ts_resolver::ImportResolutionCache>,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Self {
        let resolver = GraphImportResolver::new(
            glob_inputs.tsconfig,
            glob_inputs.tsconfig_catalog,
            glob_inputs.graph_files,
            None,
            import_resolution_cache,
            session,
        );
        session.record_work("symbol_index.builds", 1);
        let mut index = Self::build_index(
            &glob_inputs,
            &resolver,
            facts,
            workspaces.workspace,
            workspaces.created_require,
        );
        index.add_graphql_file_importers(&glob_inputs, &resolver, workspaces.workspace, session);
        index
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
            GlobMatchInputs::new(root, tsconfig, None, graph_files),
            facts,
            SymbolIndexWorkspaceProjections {
                workspace: &workspace,
                created_require: &workspace,
            },
            None,
            session,
        )
    }

    fn from_source_buckets(source_buckets: SourceBuckets) -> Self {
        let mut sources = crate::fx::fx_map_with_capacity(source_buckets.len());

        for (source, entries) in source_buckets {
            let mut importers = Vec::with_capacity(entries.len());
            // Many importer rows can share a symbol; grow by distinct keys
            // instead of reserving a hash bucket for every import occurrence.
            let mut by_symbol = fx_map();
            let mut readers = Vec::new();
            let mut barrel_exports = fx_set();
            for entry in entries {
                let (imported_name, importer) = match entry {
                    SourceBucketEntry::File(path) => {
                        importers.push(path);
                        continue;
                    }
                    SourceBucketEntry::Reader(reader) => {
                        readers.push(reader);
                        continue;
                    }
                    SourceBucketEntry::BarrelExport(name) => {
                        barrel_exports.insert(name);
                        continue;
                    }
                    SourceBucketEntry::Symbol(name, record) => (name, record),
                };
                importers.push(importer.0.clone());
                by_symbol
                    .entry(imported_name)
                    .or_insert_with(Vec::new)
                    .push(importer);
            }
            importers.sort_by(|left, right| left.as_os_str().cmp(right.as_os_str()));
            importers.dedup();
            sources.insert(
                source,
                SourceIndex {
                    by_symbol,
                    file_importers: importers,
                    readers,
                    barrel_exports,
                },
            );
        }

        Self { sources, jsdoc_gaps: Vec::new(), graphql_gaps: Vec::new() }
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
include!("symbol_index_explicit.rs");
include!("symbol_index_graphql.rs");
