impl ImportResolution for ModuleNameMapperResolver<'_> {
    fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        self.resolve_for_load(specifier, importing_file, ImportKind::Static)
    }

    fn resolve_for_load(
        &self,
        specifier: &str,
        importing_file: &Path,
        kind: ImportKind,
    ) -> Option<PathBuf> {
        apply_compiled_mapper_with_origin(&self.mappings, specifier)
            .into_iter()
            .find_map(|(mapped, origin)| {
                let (from, load) = origin
                    .filter(|_| !mapped.starts_with('.') && !Path::new(&mapped).is_absolute())
                    .map_or((importing_file, kind), |origin| {
                        (origin, ImportKind::RequireResolve)
                    });
                self.resolve_mapped(&mapped, from, load)
            })
            .or_else(|| self.inner.resolve_for_load(specifier, importing_file, kind))
    }

    fn resolution_candidates(&self, specifier: &str, importing_file: &Path) -> BTreeSet<PathBuf> {
        self.resolution_candidates_for_load(specifier, importing_file, ImportKind::Static)
    }

    fn resolution_candidates_for_load(
        &self,
        specifier: &str,
        importing_file: &Path,
        kind: ImportKind,
    ) -> BTreeSet<PathBuf> {
        let mut candidates =
            self.inner
                .resolution_candidates_for_load(specifier, importing_file, kind);
        for (mapped, origin) in apply_compiled_mapper_with_origin(&self.mappings, specifier) {
            let (from, load) = origin
                .filter(|_| !mapped.starts_with('.') && !Path::new(&mapped).is_absolute())
                .map_or((importing_file, kind), |origin| {
                    (origin, ImportKind::RequireResolve)
                });
            candidates.extend(
                self.inner
                    .resolution_candidates_for_load(&mapped, from, load),
            );
            let path = Path::new(&mapped);
            if path.is_absolute() {
                candidates.extend(extension_candidates(path));
            }
        }
        candidates
    }

    fn visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        self.inner.visible_files()
    }

    fn classify_import(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        self.inner
            .classify_import(specifier, importing_file, workspace, visible_files, kind)
    }

    fn matches_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool {
        !apply_compiled_mapper(&self.mappings, specifier).is_empty()
            || self.inner.matches_paths_alias(specifier, importing_file)
    }
}
