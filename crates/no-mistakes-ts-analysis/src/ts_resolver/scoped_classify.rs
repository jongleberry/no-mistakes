use no_mistakes_ts_facts::extract::ImportKind;

/// Keep the syntax kind for graph edges, but select package conditions
/// using the emitted operation. Dynamic imports stay ESM in CommonJS.
#[doc(hidden)]
pub fn workspace_import_kind(
    resolver: &dyn ImportResolverFacade,
    workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
    importer: &Path,
    kind: ImportKind,
) -> ImportKind {
    if kind != ImportKind::Static
        || !matches!(
            resolver.compiler_module(importer),
            Some("node16" | "nodenext")
        )
    {
        return kind;
    }
    node_static_import_kind(workspace, importer)
}

#[doc(hidden)]
pub fn node_static_import_kind(
    workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
    importer: &Path,
) -> ImportKind {
    match importer.extension().and_then(|ext| ext.to_str()) {
        Some("cts" | "cjs") => ImportKind::Require,
        Some("mts" | "mjs") => ImportKind::Static,
        _ if workspace.package_type_for_file(importer) == Some("module") => ImportKind::Static,
        _ => ImportKind::Require,
    }
}

impl ScopedImportResolver<'_> {
    fn conditions_for(&self, importer: &ScopedPath) -> &[String] {
        if !self.has_custom_conditions {
            return &[];
        }
        self.importer_selection(importer).map_or(&[], |index| {
            self.catalog.configs[index].custom_conditions.as_slice()
        })
    }

    fn possible_conditions_for(&self, importer: &ScopedPath) -> &[String] {
        if !self.has_possible_custom_conditions {
            return &[];
        }
        self.importer_selection(importer).map_or(&[], |index| {
            self.catalog.configs[index]
                .possible_custom_conditions
                .as_slice()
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
        let mut result =
            self.classify_target(specifier, importing_file, workspace, visible_files, kind);
        if kind == ImportKind::Type
            && result
                .resolver_path()
                .is_some_and(|path| path.extension().is_some_and(|ext| ext == "json"))
            && !self
                .importer_selection(importing_file)
                .is_some_and(|i| self.catalog.configs[i].resolves_json)
        {
            let json = result.resolver_target.take();
            if self.possible_bundler(importing_file).is_some_and(|mode| mode.json) {
                result.possible_target = json;
            }
        } else if is_relative_specifier(specifier)
            && (result.preferred_path().is_none()
                || (specifier.contains('#') && !specifier.contains('?')))
            && self.possible_bundler(importing_file).is_some_and(|mode| mode.suffix)
        {
            if let Some(confirmed) = result.preferred_path() {
                // Bundler lookup tries the literal suffix before stripping '#'.
                // Keep the ordinary target and avoid caching a speculative mode.
                let mut possible = self.resolver_for(importing_file);
                possible.bundler = true;
                result.possible_target = possible.resolve_uncached(specifier, importing_file)
                    .filter(|path| path != confirmed);
                return result;
            }
            result.possible_target = resolve_specifier_forms(specifier, |literal| {
                let path = importing_file.with_file_name(literal);
                ImportResolver::suffix_candidate(&path, &mut |file, _| {
                    visible_files.contains_visible(file)
                })
            });
        } else if !specifier.starts_with('.') && result.resolver_path().is_none() {
            let possible = self.possible_conditions_for(importing_file);
            if !possible.is_empty() {
                let load = workspace_import_kind(self, workspace, importing_file, kind).into();
                let candidate = workspace.classify_workspace_load(
                    specifier,
                    importing_file,
                    visible_files,
                    load,
                    possible,
                    || false,
                );
                if let Some(target) =
                    candidate.filter(|target| Some(target.as_path()) != result.workspace_path())
                {
                    result.possible_target = Some(target);
                }
            }
        }
        result
    }

    fn possible_bundler(&self, importer: &ScopedPath) -> Option<PossibleBundler> {
        self.importer_selection(importer)
            .and_then(|i| self.catalog.configs[i].possible_bundler)
    }

    fn classify_target(
        &self,
        specifier: &str,
        importing_file: &ScopedPath,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        let local = facade::local_load(importing_file, kind);
        let mut kind = kind;
        if !specifier.starts_with('.') {
            kind = workspace_import_kind(self, workspace, importing_file, kind);
            let conditions = self.conditions_for(importing_file);
            // Both inner resolvers take one kind. A CommonJS declaration needs
            // type lookup for local aliases and require conditions for packages.
            let split_load = local == ImportKind::Type && kind == ImportKind::Require;
            if split_load || !conditions.is_empty() {
                let resolver_target = self.resolve(specifier, importing_file);
                let workspace_target = workspace.classify_workspace_load(
                    specifier,
                    importing_file,
                    visible_files,
                    kind.into(),
                    conditions,
                    || resolver_target.is_some(),
                );
                let resolver_target = resolver_target.or_else(|| {
                    (local == ImportKind::Type && workspace_target.is_none())
                        .then(|| self.type_declaration(specifier, importing_file))
                        .flatten()
                });
                return ImportClassification {
                    possible_target: None,
                    resolver_target,
                    workspace_recognized: workspace_target.is_some()
                        || workspace.recognizes_specifier_from(specifier, importing_file),
                    workspace_target,
                }
                .with_local_target(self, local);
            }
        }
        if let Some(resolver) = self.fixed_resolver_for(importing_file) {
            return resolver.classify_import(
                specifier,
                importing_file,
                workspace,
                visible_files,
                kind,
            );
        }
        self.resolver_for(importing_file).classify_import(
            specifier,
            importing_file,
            workspace,
            visible_files,
            kind,
        )
    }
}

/// The declaration file TypeScript reads for a module file: `x.d.mts` beside
/// `x.mts` or `x.mjs`, `x.d.cts` beside `x.cts` or `x.cjs`, otherwise `x.d.ts`.
pub fn declaration_sibling(path: &Path) -> Option<PathBuf> {
    if is_declaration_path(path) {
        return None;
    }
    let declaration = match path.extension()?.to_str()? {
        "mts" | "mjs" => "d.mts",
        "cts" | "cjs" => "d.cts",
        "ts" | "tsx" | "js" | "jsx" => "d.ts",
        _ => return None,
    };
    Some(path.with_extension(declaration))
}
