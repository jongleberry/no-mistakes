pub enum ProjectImportResolver<'a> {
    Scoped(Box<ScopedImportResolver<'a>>),
    Legacy(ImportResolver<'a>),
}

impl<'a> ProjectImportResolver<'a> {
    pub fn new(
        tsconfig: &'a TsConfig,
        catalog: Option<&'a TsConfigCatalog>,
        visible: &'a dyn VisiblePathLookup,
        shared_cache: Option<&'a ImportResolutionCache>,
        session: &'a dyn crate::ts_resolver::ResolverSession,
    ) -> Self {
        match catalog {
            Some(catalog) => {
                let resolver = ScopedImportResolver::new_in_session(catalog, visible, session);
                Self::Scoped(Box::new(match shared_cache {
                    Some(cache) => resolver.with_shared_cache(cache),
                    None => resolver,
                }))
            }
            None => {
                let resolver = ImportResolver::new_in_session(tsconfig, Some(visible), session);
                Self::Legacy(match shared_cache {
                    Some(cache) => resolver.with_shared_cache(cache),
                    None => resolver,
                })
            }
        }
    }

    #[doc(hidden)]
    pub fn new_with_prepared_visible(
        tsconfig: &'a TsConfig,
        catalog: Option<&'a TsConfigCatalog>,
        visible: Arc<dyn VisiblePathLookup>,
        shared_cache: Option<&'a ImportResolutionCache>,
        session: &'a dyn crate::ts_resolver::ResolverSession,
    ) -> Self {
        match catalog {
            Some(catalog) => {
                let resolver =
                    ScopedImportResolver::new_in_session_with_prepared(catalog, visible, session);
                Self::Scoped(Box::new(match shared_cache {
                    Some(cache) => resolver.with_shared_cache(cache),
                    None => resolver,
                }))
            }
            None => {
                let resolver =
                    ImportResolver::new_in_session_with_prepared(tsconfig, visible, session);
                Self::Legacy(match shared_cache {
                    Some(cache) => resolver.with_shared_cache(cache),
                    None => resolver,
                })
            }
        }
    }

    #[doc(hidden)]
    pub fn cached_scope_index_for(&self, importing_file: &Path) -> Option<Option<usize>> {
        match self {
            Self::Scoped(resolver) => resolver.cached_importer_selection(importing_file),
            Self::Legacy(_) => None,
        }
    }
}

impl ImportResolution for ProjectImportResolver<'_> {
    fn possible_custom_conditions(&self, importer: &Path) -> &[String] {
        match self {
            Self::Scoped(resolver) => resolver.possible_custom_conditions(importer),
            Self::Legacy(_) => &[],
        }
    }

    fn custom_conditions(&self, importer: &Path) -> &[String] {
        match self {
            Self::Scoped(resolver) => resolver.custom_conditions(importer),
            Self::Legacy(resolver) => resolver.custom_conditions(),
        }
    }

    fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        match self {
            Self::Scoped(resolver) => resolver.resolve(specifier, importing_file),
            Self::Legacy(resolver) => resolver.resolve(specifier, importing_file),
        }
    }

    fn resolution_candidates(
        &self,
        specifier: &str,
        importing_file: &Path,
    ) -> std::collections::BTreeSet<PathBuf> {
        match self {
            Self::Scoped(resolver) => resolver.resolution_candidates(specifier, importing_file),
            Self::Legacy(resolver) => resolver.resolution_candidates(specifier, importing_file),
        }
    }

    fn verbatim_module_syntax(&self, importing_file: &Path) -> bool {
        match self {
            Self::Scoped(resolver) => ImportResolution::verbatim_module_syntax(resolver.as_ref(), importing_file),
            Self::Legacy(_) => false,
        }
    }

    fn compiler_module(&self, importing_file: &Path) -> Option<&str> {
        match self {
            Self::Scoped(resolver) => ImportResolution::compiler_module(resolver.as_ref(), importing_file),
            Self::Legacy(_) => None,
        }
    }

    fn emit_options_for_catalog(
        &self,
        catalog: &TsConfigCatalog,
        importing_file: &Path,
    ) -> Option<Option<&EmitOptions>> {
        match self {
            Self::Scoped(resolver) => resolver.emit_options_for_catalog(catalog, importing_file),
            Self::Legacy(_) => None,
        }
    }

    fn visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        match self {
            Self::Scoped(resolver) => ImportResolution::visible_files(resolver.as_ref()),
            Self::Legacy(resolver) => ImportResolution::visible_files(resolver),
        }
    }

    fn classify_import(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        match self {
            Self::Scoped(resolver) => {
                resolver.classify_import(specifier, importing_file, workspace, visible_files, kind)
            }
            Self::Legacy(resolver) => {
                resolver.classify_import(specifier, importing_file, workspace, visible_files, kind)
            }
        }
    }

    fn matches_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool {
        match self {
            Self::Scoped(resolver) => resolver.matches_paths_alias(specifier, importing_file),
            Self::Legacy(resolver) => resolver.matches_paths_alias(specifier, importing_file),
        }
    }

    fn matches_only_catchall_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool {
        match self {
            Self::Scoped(resolver) => {
                resolver.matches_only_catchall_paths_alias(specifier, importing_file)
            }
            Self::Legacy(resolver) => resolver.matches_only_catchall_alias(specifier),
        }
    }

    fn mapped_paths(&self, specifier: &str, importing_file: &Path) -> Vec<PathBuf> {
        match self {
            Self::Scoped(resolver) => resolver.mapped_paths(specifier, importing_file),
            Self::Legacy(resolver) => resolver.mapped_paths(specifier),
        }
    }

    fn mapped_prefix_paths(
        &self,
        prefix: &str,
        importing_file: &Path,
    ) -> Vec<MappedPrefixEntry> {
        match self {
            Self::Scoped(resolver) => resolver.mapped_prefix_paths(prefix, importing_file),
            Self::Legacy(resolver) => resolver.mapped_prefix_paths(prefix),
        }
    }
}
