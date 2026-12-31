impl<'a> ScopedImportResolver<'a> {
    fn importer_selection(&self, importing_file: &ScopedPath) -> Option<usize> {
        if let Some(selection) = self.importer_selections.selections.get(importing_file) {
            return *selection;
        }
        let importing_file = normalize_path(importing_file);
        match self
            .importer_selections
            .selections
            .entry(importing_file.clone())
        {
            ScopedEntry::Occupied(entry) => *entry.get(),
            ScopedEntry::Vacant(entry) => {
                self.importer_selections
                    .builds
                    .fetch_add(1, ScopedOrdering::Relaxed);
                let selection = match self.session {
                    Some(session) => self.catalog.scoped_selection(&importing_file, session),
                    None => self.catalog.resolver_scope_index_for(&importing_file),
                };
                entry.insert(selection);
                selection
            }
        }
    }

    fn verbatim_module_syntax_for(&self, importing_file: &ScopedPath) -> bool {
        self.catalog
            .verbatim_module_syntax_at(self.importer_selection(importing_file))
    }

    fn compiler_module_for(&self, importing_file: &ScopedPath) -> Option<&str> {
        self.catalog
            .module_at(self.importer_selection(importing_file))
    }

    fn emit_options_for_catalog<'s>(
        &'s self,
        catalog: &TsConfigCatalog,
        importing_file: &ScopedPath,
    ) -> Option<Option<&'s EmitOptions>> {
        std::ptr::eq(self.catalog, catalog)
            .then(|| self.catalog.emit_at(self.importer_selection(importing_file)))
    }

    #[doc(hidden)]
    pub fn cached_importer_selection(&self, importing_file: &ScopedPath) -> Option<Option<usize>> {
        if let Some(selection) = self.importer_selections.selections.get(importing_file) {
            return Some(*selection);
        }
        let normalized = normalize_path(importing_file);
        if let Some(selection) = self.importer_selections.selections.get(&normalized) {
            return Some(*selection);
        }
        if self.fixed_resolver.is_some() && self.catalog.is_forced() {
            return Some((!self.catalog.configs.is_empty()).then_some(0));
        }
        None
    }

    #[doc(hidden)]
    pub fn importer_selection_build_count(&self) -> usize {
        self.importer_selections
            .builds
            .load(ScopedOrdering::Relaxed)
    }

    fn fixed_resolver_for(&self, importing_file: &ScopedPath) -> Option<&ImportResolver<'a>> {
        let resolver = self.fixed_resolver.as_ref()?;
        let Some((root, config_dir)) = &self.automatic_fixed_roots else {
            return Some(resolver);
        };
        let inside = |path: &ScopedPath| path.starts_with(root) || path.starts_with(config_dir);
        if let Some(session) = self.session {
            // Resolve parent steps through symlinks before lexical normalization.
            let normalized = normalize_path(importing_file);
            if normalized.as_os_str() == importing_file.as_os_str() {
                let alias = session.importer_alias(importing_file);
                return inside(alias.as_deref().unwrap_or(importing_file)).then_some(resolver);
            }
        }
        inside(&canonical_or_normalized(importing_file)).then_some(resolver)
    }
}
