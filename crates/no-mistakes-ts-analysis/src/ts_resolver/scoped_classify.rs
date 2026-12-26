use no_mistakes_ts_facts::extract::ImportKind;

impl ScopedImportResolver<'_> {
    fn conditions_for(&self, importer: &ScopedPath) -> &[String] {
        if !self.has_custom_conditions {
            return &[];
        }
        self.importer_selection(importer).map_or(&[], |index| {
            self.catalog.configs[index].custom_conditions.as_slice()
        })
    }

    pub fn classify_import(
        &self,
        specifier: &str,
        importing_file: &ScopedPath,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        if !specifier.starts_with('.') {
            let conditions = self.conditions_for(importing_file);
            if !conditions.is_empty() {
                let workspace_target = workspace.resolve_with_conditions(
                    specifier,
                    importing_file,
                    visible_files,
                    kind.into(),
                    conditions,
                );
                let resolver_target = self.resolve(specifier, importing_file).or_else(|| {
                    (kind == ImportKind::Type && workspace_target.is_none())
                        .then(|| self.type_declaration(specifier, importing_file))
                        .flatten()
                });
                return ImportClassification {
                    resolver_target,
                    workspace_recognized: workspace_target.is_some()
                        || workspace.recognizes_specifier_from(specifier, importing_file),
                    workspace_target,
                }
                .with_local_target(self, kind);
            }
        }
        let classify = |resolver: &ImportResolver<'_>| {
            resolver.classify_import(specifier, importing_file, workspace, visible_files, kind)
        };
        let mut found = match self.fixed_resolver_for(importing_file) {
            Some(resolver) => classify(resolver),
            None => classify(&self.resolver_for(importing_file)),
        };
        if found.preferred_path().is_none() && is_relative_specifier(specifier) {
            found.resolver_target = self.bundler_suffix(specifier, importing_file, visible_files);
        }
        found
    }

    // Bundler resolution can append an extension to the entire basename even
    // when the last component looks like a source or asset extension.
    fn bundler_suffix(
        &self,
        specifier: &str,
        importer: &Path,
        visible: &dyn VisiblePathLookup,
    ) -> Option<PathBuf> {
        let specifier = strip_specifier_query_fragment(specifier);
        explicit_extension(Path::new(specifier))?;
        let config = &self.catalog.configs[self.importer_selection(importer)?];
        let bundler = match &config.module_resolution {
            Some(mode) => mode.eq_ignore_ascii_case("bundler"),
            None => config
                .module
                .as_deref()
                .is_some_and(|m| m.eq_ignore_ascii_case("preserve")),
        };
        if !bundler || specifier.ends_with('/') {
            return None;
        }
        let base = normalize_path(&importer.parent()?.join(specifier));
        [".ts", ".tsx", ".d.ts", ".js", ".jsx"]
            .into_iter()
            .find_map(|suffix| {
                let mut name = base.as_os_str().to_owned();
                name.push(suffix);
                let candidate = PathBuf::from(name);
                visible.contains_visible(&candidate).then_some(candidate)
            })
    }
}
