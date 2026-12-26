/// Configuration identity for request-owned supplemental resolver projections.
/// Manifest/config contents are frozen by SourceStore for the invocation.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct CatalogProjectionKey {
    forced: bool,
    covering_ownership: bool,
    broken_dirs: Vec<PathBuf>,
    configs: Vec<(PathBuf, ResolverCacheScopeKey, Option<PossibleBundler>)>,
}

impl TsConfigCatalog {
    pub fn projection_key(&self) -> CatalogProjectionKey {
        CatalogProjectionKey {
            forced: self.forced,
            covering_ownership: self.covering_ownership,
            broken_dirs: self.broken_dirs.clone(),
            configs: self
                .configs
                .iter()
                .map(|config| {
                    (
                        config.path.clone(),
                        ResolverCacheScopeKey::for_lookup(
                            &config.config,
                            None,
                            config.resolution_mode(),
                            &config.identity,
                        ),
                        config.possible_bundler,
                    )
                })
                .collect(),
        }
    }
}
