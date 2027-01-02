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
            self.with_conditions(conditions, |combined| {
                workspace.visit_candidates_before_target(
                    specifier, (importing_file, combined), None, visible_files, kind.into(), visit,
                );
            });
        }
    }

    /// TypeScript reads a type import from the declaration beside the module it
    /// names. Ask only when nothing else matched: a value import loads the
    /// module itself, so a declaration never satisfies it.
    fn type_declaration(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        let visible = |file: &PathBuf| CandidateKind::File.matches(self, file);
        let mut found = None;
        self.resolve_matching(specifier, importing_file, &mut |candidate, kind| {
            // Substitute only an explicit declaration, never a probe generated
            // for an extensionless or JavaScript import.
            found = if matches!(kind, CandidateKind::File) && is_declaration_path(candidate) {
                let stem = candidate.with_extension("");
                let extensions: &[&str] = match explicit_extension(candidate) {
                    Some("mts") => &["mts"],
                    Some("cts") => &["cts"],
                    _ => &["ts", "tsx"],
                };
                extensions.iter().map(|ext| stem.with_extension(ext)).find(visible)
            } else {
                declaration_sibling(candidate).filter(visible)
            };
            found.is_some()
        });
        if found.is_some() || is_relative_specifier(specifier) || Path::new(specifier).is_absolute() {
            return found;
        }
        self.alias_bases(specifier).find_map(|base| self.alias_type_entry(&base))
    }

    fn alias_bases<'a>(&'a self, specifier: &'a str) -> impl Iterator<Item = PathBuf> + 'a {
        let config = self.tsconfig();
        let dir = config.base_url.as_ref().unwrap_or(&config.paths_dir);
        self.matching_aliases(specifier).flat_map(move |(capture, replacements)| {
            replacements.iter().map(move |entry| dir.join(entry.replace('*', &capture)))
        })
    }

    fn path_alias_candidates(&self, specifier: &str) -> std::collections::BTreeSet<PathBuf> {
        self.alias_bases(specifier)
            .flat_map(|base| self.path_resolution_candidates(&base))
            .collect()
    }

    fn path_resolution_candidates(&self, base: &Path) -> std::collections::BTreeSet<PathBuf> {
        let mut candidates = std::collections::BTreeSet::new();
        self.with_module_suffixes(&mut |candidate, _| {
            candidates.insert(candidate.to_path_buf());
            false
        }, |probe| self.try_path(base, &mut |p, k| probe(p, k)));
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
        let possible_conditions = self.possible_conditions_for(importer);
        let visit_with = |resolver: &ImportResolver<'_>| {
            // A surviving platform file can hide a deleted Jest or Vitest load.
            // Probe both orders per import because the iterator is single-use.
            let plain = resolver.module_suffixes.as_ref().map(|_| {
                self.resolver_for(importer).with_module_suffix_list(None)
            });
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
                            (specifier, importer, import_kind), workspace, visible_files,
                            conditions, suffixes, &mut visit,
                        );
                    }
                    workspace.visit_candidates_before_target(
                        specifier, (importer, conditions), target, visible_files, load, &mut visit,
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

include!("resolver_type_require.rs");
