impl TsConfigCatalog {
    fn applicable_configs<'a>(&'a self, importing_file: &Path) -> Vec<(usize, &'a CatalogConfig)> {
        let mut applicable = self
            .unrestricted_ownership
            .iter()
            .filter_map(|index| {
                let config = &self.configs[*index];
                config
                    .owns_source(importing_file)
                    .then_some((*index, config))
            })
            .collect::<Vec<_>>();
        for dir in importing_file.ancestors() {
            if let Some(indexes) = self.ownership_by_dir.get(dir) {
                applicable.extend(indexes.iter().filter_map(|index| {
                    let config = &self.configs[*index];
                    config
                        .owns_source(importing_file)
                        .then_some((*index, config))
                }));
            }
        }
        applicable
    }
}

impl TsConfigCatalog {
    /// Extra paths to check alongside the lexical and real config directories
    /// from `map_config_scopes`. None means the selected scopes can own files
    /// anywhere, so the caller must use normal catalog selection.
    #[doc(hidden)]
    pub fn additional_scope_roots(&self, active: impl Fn(usize) -> bool) -> Option<Vec<PathBuf>> {
        if self.forced {
            return None;
        }
        let mut roots = Vec::new();
        for &index in &self.unrestricted_ownership {
            if !active(index) {
                continue;
            }
            let matcher = &self.configs[index].matcher;
            if let Some(files) = &matcher.files {
                roots.extend(files.iter().cloned());
            }
            for rule in matcher.includes.iter().flatten() {
                if rule.absolute {
                    return None;
                }
                roots.push(rule.base.clone());
            }
        }
        Some(roots)
    }
}
