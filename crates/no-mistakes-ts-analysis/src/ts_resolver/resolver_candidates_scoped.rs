impl ScopedImportResolver<'_> {
    /// Visit candidates above the first surviving local resolution, including
    /// workspace subpaths and package imports when the TypeScript paths fail.
    /// Unresolved imports retain the TypeScript candidate scan.
    #[doc(hidden)]
    pub fn visit_candidates_before_targets<'a>(
        &self,
        importer: &Path,
        imports: impl IntoIterator<Item = (&'a str, Option<&'a Path>, ImportKind)>,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        mut visit: impl FnMut(&Path),
    ) {
        let conditions = self.conditions_for(importer);
        let possible_conditions = self.possible_conditions_for(importer);
        let visit_with = |resolver: &ImportResolver<'_>| {
            // A surviving platform file can hide a deleted Jest or Vitest load.
            // Probe both orders per import because the iterator is single-use.
            let plain = resolver
                .module_suffixes
                .as_ref()
                .map(|_| self.resolver_for(importer).with_module_suffix_list(None));
            for (specifier, current, import_kind) in imports {
                if let Some(runner) = &plain {
                    runner.resolve_matching(specifier, importer, &mut |candidate, kind| {
                        if kind.matches(runner, candidate) {
                            return true;
                        }
                        visit(candidate);
                        false
                    });
                    if import_kind == ImportKind::RequireResolve && specifier.starts_with('.') {
                        continue;
                    }
                }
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
                    && !resolver.matches_alias(specifier)
                    && workspace.recognizes_specifier_from(specifier, importer);
                let target = match (resolved, current) {
                    (None, Some(target)) => Some(Some(target)),
                    (None, None) if unresolved_workspace => Some(None),
                    _ => None,
                };
                if let Some(target) = target {
                    let load = workspace_import_kind(self, workspace, importer, import_kind).into();
                    if let Some(suffixes) = resolver.module_suffixes.as_deref() {
                        resolver.visit_workspace_suffixes(
                            (specifier, importer, import_kind),
                            workspace,
                            visible_files,
                            conditions,
                            suffixes,
                            &mut visit,
                        );
                    }
                    workspace.visit_candidates_before_target(
                        specifier,
                        (importer, conditions),
                        target,
                        visible_files,
                        load,
                        &mut visit,
                    );
                    if !possible_conditions.is_empty() {
                        workspace.visit_candidates_before_target(
                            specifier,
                            (importer, possible_conditions),
                            target,
                            visible_files,
                            load,
                            &mut visit,
                        );
                    }
                }
            }
        };
        if self
            .possible_bundler(importer)
            .is_some_and(|mode| mode.suffix)
        {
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

    fn type_declaration(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        if let Some(resolver) = self.fixed_resolver_for(importing_file) {
            return resolver.type_declaration(specifier, importing_file);
        }
        self.resolver_for(importing_file)
            .type_declaration(specifier, importing_file)
    }
}
