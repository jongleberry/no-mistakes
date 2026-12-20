impl ImportResolver<'_> {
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
            Item = (
                &'a str,
                Option<&'a Path>,
                no_mistakes_ts_facts::extract::ImportKind,
            ),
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
                        crate::workspace_resolution::WorkspaceLoadKind::from(import_kind),
                        &mut visit,
                    );
                }
            }
        };
        if let Some(resolver) = self.fixed_resolver_for(importer) {
            visit_with(resolver);
        } else {
            visit_with(&self.resolver_for(importer));
        }
    }
}
