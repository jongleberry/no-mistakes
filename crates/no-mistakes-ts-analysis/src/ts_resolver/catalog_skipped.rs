/// A nested config found by scanning that could not be read, parsed or
/// extended. It owns no file, so its folder keeps the ancestor's config.
struct SkippedConfig {
    dir: PathBuf,
    real_dir: PathBuf,
    diagnostics: Vec<TsConfigDiagnostic>,
}

impl CatalogBuilder<'_> {
    /// Hold back every diagnostic that loading `path` added to `reported`.
    /// Repositories keep broken configs as fixtures, so a report shows them
    /// only when it follows a file they would have owned.
    fn skip_config(
        &mut self,
        path: &Path,
        error: String,
        reported: BTreeSet<TsConfigDiagnostic>,
    ) {
        self.invalid_config(path, error);
        let diagnostics = self.diagnostics.difference(&reported).cloned().collect();
        self.diagnostics = reported;
        let dir = path.parent().unwrap_or(&self.root).to_path_buf();
        let real_dir = real_path(&dir).unwrap_or_else(|| dir.clone());
        self.skipped.insert(
            path.to_path_buf(),
            SkippedConfig { dir, real_dir, diagnostics },
        );
    }
}

impl TsConfigCatalog {
    /// Record the diagnostics of each skipped config that sits nearer to one of
    /// `files` than the config selected for it. Those files resolve with an
    /// ancestor's aliases, so their edges can be missing or wrong.
    pub fn record_skipped_configs<'a>(&self, files: impl IntoIterator<Item = &'a Path> + Clone) {
        for skipped in &self.skipped {
            let depth = path_depth(&skipped.real_dir);
            let affected = files.clone().into_iter().any(|file| {
                (file.starts_with(&skipped.dir) || file.starts_with(&skipped.real_dir))
                    && is_config_source(file, true)
                    && self.selection(file).is_none_or(|index| {
                        self.configs[index].matcher.ownership_depth() < depth
                    })
            });
            if affected {
                for diagnostic in &skipped.diagnostics {
                    self.push_diagnostic(diagnostic.clone());
                }
            }
        }
    }
}
