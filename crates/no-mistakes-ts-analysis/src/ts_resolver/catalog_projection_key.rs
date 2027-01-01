#[derive(Clone, PartialEq, Eq, Hash)]
struct CatalogConfigProjectionKey {
    path: PathBuf,
    scope: ResolverCacheScopeKey,
    possible_bundler: Option<PossibleBundler>,
    module_suffixes: Option<Arc<[String]>>,
    custom_conditions: Vec<String>,
    possible_custom_conditions: Vec<String>,
}

/// Configuration identity for request-owned supplemental resolver projections.
/// Manifest/config contents are frozen by SourceStore for the invocation.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct CatalogProjectionKey {
    forced: bool,
    covering_ownership: bool,
    broken_dirs: Vec<PathBuf>,
    configs: Vec<CatalogConfigProjectionKey>,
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
                .map(|config| CatalogConfigProjectionKey {
                    path: config.path.clone(),
                    scope: ResolverCacheScopeKey::for_lookup(
                        &config.config,
                        None,
                        config.resolution_mode(),
                        &config.identity,
                    ),
                    possible_bundler: config.possible_bundler,
                    module_suffixes: config.module_suffixes.clone(),
                    custom_conditions: config.custom_conditions.clone(),
                    possible_custom_conditions: config.possible_custom_conditions.clone(),
                })
                .collect(),
        }
    }
}
