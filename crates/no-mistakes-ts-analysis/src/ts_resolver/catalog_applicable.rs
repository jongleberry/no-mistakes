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
