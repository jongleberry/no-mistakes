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

include!("project_resolver_facade.rs");
