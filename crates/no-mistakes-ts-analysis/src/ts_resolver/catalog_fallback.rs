impl TsConfigCatalog {
    fn nearest_fallback(&self, file: &Path) -> Option<usize> {
        for dir in file.ancestors() {
            let Some(indexes) = self.fallback_by_dir.get(dir) else {
                continue;
            };
            let valid = indexes
                .iter()
                .map(|index| (*index, &self.configs[*index]))
                .collect::<Vec<_>>();
            let depth = valid.first().map(|(_, config)| config.matcher.ownership_depth());
            if depth.is_none_or(|depth| self.blocked_by_broken_boundary(file, depth)) {
                return None;
            }
            // The rooted catalog that rule evaluators use never guesses between
            // configs in one directory: it reports them and selects none.
            if !self.covering_ownership {
                return self.deepest_unique(file, &valid);
            }
            if valid.len() == 1 {
                return Some(valid[0].0);
            }
            if let Some(selected) = self.fallback_within_shared_dir(&valid) {
                return Some(selected);
            }
            // Several configs in one directory with no deterministic alias
            // choice must not drop every project alias: continue upward to the
            // nearest directory that has one.
        }
        None
    }

    /// Pick one config out of several in the same directory, preferring the
    /// projection that keeps the most aliases resolvable. The primary
    /// `tsconfig.json` (else `jsconfig.json`) wins when it declares aliases
    /// itself or through `extends`; otherwise the referenced siblings win when
    /// they all share one alias projection; anything else is ambiguous and the
    /// caller continues to an ancestor directory.
    fn fallback_within_shared_dir(&self, valid: &[(usize, &CatalogConfig)]) -> Option<usize> {
        let primary = valid
            .iter()
            .find(|(_, config)| config.path.file_name() == Some(std::ffi::OsStr::new("tsconfig.json")))
            .or_else(|| {
                valid
                    .iter()
                    .find(|(_, config)| config.path.file_name() == Some(std::ffi::OsStr::new("jsconfig.json")))
            })?;
        if declares_aliases(&primary.1.config) {
            return Some(primary.0);
        }
        // `valid` is catalog-ordered (sorted by config path), so the choice
        // does not depend on the order references are written in.
        let referenced = valid
            .iter()
            .filter(|(_, config)| {
                config.path != primary.1.path && primary.1.references.contains(&config.path)
            })
            .copied()
            .collect::<Vec<_>>();
        let first = referenced.first()?;
        if !declares_aliases(&first.1.config) {
            return None;
        }
        let shared = referenced.iter().all(|(_, config)| {
            config.config.paths == first.1.config.paths
                && (config.config.paths.is_empty()
                    || config.config.paths_dir == first.1.config.paths_dir)
                && config.config.base_url == first.1.config.base_url
        });
        shared.then_some(first.0)
    }
}

/// `baseUrl` resolves bare specifiers on its own, so it is an alias as much as
/// a `paths` entry is.
fn declares_aliases(config: &TsConfig) -> bool {
    !config.paths.is_empty() || config.base_url.is_some()
}
