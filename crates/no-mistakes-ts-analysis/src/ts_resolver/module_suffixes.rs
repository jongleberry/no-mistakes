fn parse_module_suffixes(value: &serde_json::Value, path: &Path) -> Result<Arc<[String]>, String> {
    string_list(value, path, "moduleSuffixes").map(Arc::from)
}

impl ImportResolver<'_> {
    pub fn with_module_suffix_list(mut self, suffixes: Option<Arc<[String]>>) -> Self {
        self.module_suffixes = suffixes;
        self
    }

    // TypeScript tries all configured suffixes for one extension before
    // advancing to the next. Keep the original probe order for aliases,
    // emitted JS substitutions and directory indexes, including deleted files.
    fn with_module_suffixes(
        &self,
        accepts: &mut impl FnMut(&Path, CandidateKind) -> bool,
        resolve: impl FnOnce(&mut dyn FnMut(&Path, CandidateKind) -> bool) -> Option<PathBuf>,
    ) -> Option<PathBuf> {
        let Some(suffixes) = &self.module_suffixes else {
            return resolve(accepts);
        };
        let mut winner = None;
        let original = resolve(&mut |path, kind| {
            winner = probe_module_suffixes(path, suffixes, |file| accepts(file, kind));
            winner.is_some()
        });
        winner.or(original)
    }
}

impl ScopedImportResolver<'_> {
    fn suffixes_for(&self, importer: &Path) -> Option<&[String]> {
        if !self.has_module_suffixes {
            return None;
        }
        self.catalog.configs[self.importer_selection(importer)?].module_suffixes.as_deref()
    }

    // Jest and Vitest can load the unsuffixed file even when TypeScript
    // selected a sibling. Reuse the same visibility, aliases and cache with
    // only moduleSuffixes removed. Keep the compiler's answer authoritative.
    fn add_plain_load(
        &self,
        result: &mut ImportClassification,
        specifier: &str,
        importer: &Path,
    ) {
        let mut runner = self.resolver_for(importer);
        if runner.module_suffixes.take().is_none() {
            return;
        }
        if let Some(path) = runner.resolve(specifier, importer) {
            if Some(path.as_path()) != result.preferred_path() {
                result.possible_targets.push(path);
            }
        }
    }
}

// Insert the suffix before the whole extension, including .d.ts.
pub(crate) fn probe_module_suffixes(
    path: &Path,
    suffixes: &[String],
    mut accepts: impl FnMut(&Path) -> bool,
) -> Option<PathBuf> {
    let name = path.file_name().and_then(|name| name.to_str());
    let Some((name, extension)) = name.and_then(|name| {
        EXTENSIONS.iter().rev().find(|ext| name.ends_with(**ext)).map(|ext| (name, ext))
    }) else {
        return accepts(path).then(|| path.to_path_buf());
    };
    let stem = &name[..name.len() - extension.len()];
    suffixes.iter().map(|suffix| path.with_file_name(format!("{stem}{suffix}{extension}")))
        .find(|candidate| accepts(candidate))
}

impl ImportResolver<'_> {
    // Replay both probe orders against the surviving inventory. A plain
    // runner load can disappear while the compiler still finds its sibling.
    fn visit_workspace_suffixes(
        &self,
        (specifier, importer, kind): (&str, &Path, ImportKind),
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible: &dyn VisiblePathLookup,
        conditions: &[String],
        suffixes: &[String],
        visit: &mut dyn FnMut(&Path),
    ) {
        if kind == ImportKind::RequireResolve || specifier.starts_with('.')
            || !workspace.recognizes_specifier_from(specifier, importer)
        {
            return;
        }
        let mode = self.module_resolution;
        let visit = std::cell::RefCell::new(visit);
        let missing = |path: &Path| visit.borrow_mut()(path);
        for suffixes in [Some(suffixes), None] {
            workspace.typescript_workspace_target(
                specifier,
                importer,
                visible,
                crate::workspace_resolution::TypeScriptLoad {
                    kind: typescript_workspace_load_kind(workspace, importer, kind, mode),
                    mode,
                    conditions,
                    runtime: None,
                    suffixes,
                    missing: Some(&missing),
                },
            );
        }
    }
}
