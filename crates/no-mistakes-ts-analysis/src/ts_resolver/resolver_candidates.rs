impl ImportResolver<'_> {
    /// Erased import-equals declarations use require mode with the types
    /// condition enabled. Keep this distinct from both runtime and ESM loads.
    pub fn classify_type_require(
        &self,
        specifier: &str,
        file: &Path,
        conditions: &[String],
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible: &dyn VisiblePathLookup,
    ) -> ImportClassification {
        let local = self.resolve(specifier, file);
        let workspace_target = workspace.classify_workspace_load(
            specifier, file, visible, crate::workspace_resolution::WorkspaceLoadKind::Require,
            conditions, || local.is_some(),
        );
        let resolver_target = local.or_else(|| self.type_declaration(specifier, file));
        ImportClassification {
            possible_target: None,
            resolver_target,
            workspace_recognized: workspace.recognizes_specifier_from(specifier, file),
            workspace_target,
        }
        .with_local_target(self, ImportKind::Type)
    }

    /// Return every local path this resolver policy may resolve to, without
    /// checking whether the path currently exists. Callers that need to
    /// account for deleted files can use this instead of reimplementing
    /// aliases, `baseUrl`, emitted-extension, index, and queue-compatibility
    /// semantics.
    pub fn resolution_candidates(
        &self,
        specifier: &str,
        importing_file: &Path,
    ) -> std::collections::BTreeSet<PathBuf> {
        let mut candidates = std::collections::BTreeSet::new();
        self.resolve_matching(specifier, importing_file, &mut |candidate, _| {
            candidates.insert(candidate.to_path_buf());
            false
        });
        candidates
    }

    /// Visit, in the order they are tried, the local files that would have
    /// satisfied an unresolved specifier. A workspace package specifier also
    /// gets the files its manifest names.
    pub fn visit_unresolved_candidates(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        (kind, conditions): (ImportKind, &[String]),
        mut visit: impl FnMut(&Path),
    ) {
        self.resolve_matching(specifier, importing_file, &mut |candidate, _| {
            visit(candidate);
            false
        });
        if !self.matches_alias(specifier)
            && workspace.recognizes_specifier_from(specifier, importing_file)
        {
            workspace.visit_candidates_before_target(
                specifier,
                (importing_file, conditions),
                None,
                visible_files,
                kind.into(),
                visit,
            );
        }
    }

    /// TypeScript reads a type import from the declaration beside the module it
    /// names. Ask only when nothing else matched: a value import loads the
    /// module itself, so a declaration never satisfies it.
    fn type_declaration(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        let mut found = None;
        self.resolve_matching(specifier, importing_file, &mut |candidate, _| {
            found = declaration_sibling(candidate)
                .filter(|declaration| CandidateKind::File.matches(self, declaration));
            found.is_some()
        });
        found
    }

    fn path_alias_candidates(&self, specifier: &str) -> std::collections::BTreeSet<PathBuf> {
        let mut candidates = std::collections::BTreeSet::new();
        for (capture, replacements) in self.matching_aliases(specifier) {
            for replacement in replacements {
                let resolved = replacement.replace('*', &capture);
                let base = self
                    .tsconfig()
                    .base_url
                    .as_ref()
                    .unwrap_or(&self.tsconfig().paths_dir)
                    .join(resolved);
                candidates.extend(self.path_resolution_candidates(&base));
            }
        }
        candidates
    }

    fn path_resolution_candidates(&self, base: &Path) -> std::collections::BTreeSet<PathBuf> {
        let mut candidates = std::collections::BTreeSet::new();
        self.try_path(base, &mut |candidate, _| {
            candidates.insert(candidate.to_path_buf());
            false
        });
        candidates
    }
}

impl ScopedImportResolver<'_> {
    /// Visit candidates above the first surviving local resolution, including
    /// workspace subpaths and package imports when the TypeScript paths fail.
    /// Unresolved imports retain the TypeScript candidate scan.
    #[doc(hidden)]
    pub fn visit_candidates_before_targets<'a>(
        &self,
        importer: &Path,
        imports: impl IntoIterator<
            Item = (&'a str, Option<&'a Path>, ImportKind),
        >,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        mut visit: impl FnMut(&Path),
    ) {
        let conditions = self.conditions_for(importer);
        let visit_with = |resolver: &ImportResolver<'_>| {
            for (specifier, current, import_kind) in imports {
                let resolved =
                    resolver.resolve_matching(specifier, importer, &mut |candidate, kind| {
                        if current.is_some_and(|target| {
                            candidate == target || kind.matches(resolver, candidate)
                        }) {
                            return true;
                        }
                        visit(candidate);
                        false
                    });
                let unresolved_workspace = current.is_none()
                    && workspace.recognizes_specifier_from(specifier, importer);
                let target = match (resolved, current) {
                    (None, Some(target)) => Some(Some(target)),
                    (None, None) if unresolved_workspace => Some(None),
                    _ => None,
                };
                if let Some(target) = target {
                    workspace.visit_candidates_before_target(
                        specifier,
                        (importer, conditions),
                        target,
                        visible_files,
                        workspace_import_kind(self, workspace, importer, import_kind).into(),
                        &mut visit,
                    );
                }
            }
        };
        if self.possible_bundler(importer).is_some_and(|mode| mode.suffix) {
            // Deleted-file recovery visits candidates without caching a resolution.
            let mut possible = self.resolver_for(importer);
            possible.bundler = true;
            visit_with(&possible);
        } else if let Some(resolver) = self.fixed_resolver_for(importer) {
            visit_with(resolver);
        } else {
            visit_with(&self.resolver_for(importer));
        }
    }
}

impl ScopedImportResolver<'_> {
    fn type_declaration(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        if let Some(resolver) = self.fixed_resolver_for(importing_file) {
            return resolver.type_declaration(specifier, importing_file);
        }
        self.resolver_for(importing_file)
            .type_declaration(specifier, importing_file)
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
