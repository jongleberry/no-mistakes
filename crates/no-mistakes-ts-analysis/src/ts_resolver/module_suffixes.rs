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
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                return accepts(path, kind);
            };
            let Some(extension) = EXTENSIONS.iter().rev().find(|ext| name.ends_with(**ext)) else {
                return accepts(path, kind);
            };
            let stem = &name[..name.len() - extension.len()];
            for suffix in suffixes.iter() {
                let candidate = path.with_file_name(format!("{stem}{suffix}{extension}"));
                if accepts(&candidate, kind) {
                    winner = Some(candidate);
                    return true;
                }
            }
            false
        });
        winner.or(original)
    }
}

impl ScopedImportResolver<'_> {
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
