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
            let load = self.emitted_workspace_load(importing_file, workspace, kind);
            self.with_conditions(conditions, |combined| {
                workspace.visit_candidates_before_target(
                    specifier,
                    (importing_file, combined),
                    None,
                    visible_files,
                    load,
                    visit,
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
                extensions
                    .iter()
                    .map(|ext| stem.with_extension(ext))
                    .find(visible)
            } else {
                declaration_sibling(candidate).filter(visible)
            };
            found.is_some()
        });
        if found.is_some() || is_relative_specifier(specifier) || Path::new(specifier).is_absolute()
        {
            return found;
        }
        self.alias_bases(specifier)
            .find_map(|base| self.alias_type_entry(&base))
    }

    fn alias_bases<'a>(&'a self, specifier: &'a str) -> impl Iterator<Item = PathBuf> + 'a {
        let config = self.tsconfig();
        let dir = config.base_url.as_ref().unwrap_or(&config.paths_dir);
        self.matching_aliases(specifier)
            .flat_map(move |(capture, replacements)| {
                replacements
                    .iter()
                    .map(move |entry| dir.join(entry.replace('*', &capture)))
            })
    }

    fn path_alias_candidates(&self, specifier: &str) -> std::collections::BTreeSet<PathBuf> {
        self.alias_bases(specifier)
            .flat_map(|base| self.path_resolution_candidates(&base))
            .collect()
    }

    fn path_resolution_candidates(&self, base: &Path) -> std::collections::BTreeSet<PathBuf> {
        let mut candidates = std::collections::BTreeSet::new();
        self.with_module_suffixes(
            &mut |candidate, _| {
                candidates.insert(candidate.to_path_buf());
                false
            },
            |probe| self.try_path(base, &mut |p, k| probe(p, k)),
        );
        candidates
    }
}

include!("resolver_candidates_scoped.rs");
include!("resolver_type_require.rs");
