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

    fn visit_unresolved_candidates(
        &self,
        importer: &Path,
        imports: &[(&str, ImportKind)],
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        visit: &mut dyn FnMut(&Path),
    ) {
        match self {
            Self::Scoped(resolver) => ImportResolution::visit_unresolved_candidates(
                resolver.as_ref(),
                importer,
                imports,
                workspace,
                visible_files,
                visit,
            ),
            Self::Legacy(resolver) => ImportResolution::visit_unresolved_candidates(
                resolver,
                importer,
                imports,
                workspace,
                visible_files,
                visit,
            ),
        }
    }

    fn verbatim_module_syntax(&self, importing_file: &Path) -> bool {
        match self {
            Self::Scoped(resolver) => {
                ImportResolution::verbatim_module_syntax(resolver.as_ref(), importing_file)
            }
            Self::Legacy(_) => false,
        }
    }

    fn compiler_module(&self, importing_file: &Path) -> Option<&str> {
        match self {
            Self::Scoped(resolver) => {
                ImportResolution::compiler_module(resolver.as_ref(), importing_file)
            }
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

    fn mapped_prefix_paths(&self, prefix: &str, importing_file: &Path) -> Vec<MappedPrefixEntry> {
        match self {
            Self::Scoped(resolver) => resolver.mapped_prefix_paths(prefix, importing_file),
            Self::Legacy(resolver) => resolver.mapped_prefix_paths(prefix),
        }
    }
}
