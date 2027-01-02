#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct TsConfig {
    /// Directory containing the entry tsconfig (used as base for relative-path resolution).
    pub dir: PathBuf,
    /// `compilerOptions.paths` entries: glob pattern → list of replacement templates.
    pub paths: Vec<(String, Vec<String>)>,
    /// Directory of the tsconfig that *defines* `paths`. May differ from `dir` when the
    /// entry tsconfig inherits `paths` via `extends`. Used to anchor alias substitution.
    pub paths_dir: PathBuf,
    /// Absolute directory used for TypeScript `baseUrl` bare-specifier resolution.
    pub base_url: Option<PathBuf>,
}

/// Load and parse a `tsconfig.json` at `path`, following `extends` chains.
///
/// `compilerOptions.paths` is inherited from the nearest ancestor that defines it;
/// a child config that defines its own `paths` takes full precedence (no merge).
/// The directory of whichever config physically contains the winning `paths` block
/// is stored in `TsConfig::paths_dir`. Relative targets are anchored there unless
/// `baseUrl` is set; `${configDir}` targets use the loaded config's folder.
pub fn load_tsconfig(path: &Path) -> Result<TsConfig> {
    load_tsconfig_with_sources(path, None)
}

pub fn load_tsconfig_from_source_store(
    path: &Path,
    sources: &dyn crate::source_access::SourceAccess,
) -> Result<TsConfig> {
    load_tsconfig_with_sources(path, Some(sources))
}

fn load_tsconfig_with_sources(
    path: &Path,
    sources: Option<&dyn crate::source_access::SourceAccess>,
) -> Result<TsConfig> {
    load_tsconfig_with_emit(path, sources).map(|(config, _)| config)
}

pub use no_mistakes_ts_facts::erased_imports::EmitOptions;

#[doc(hidden)]
#[derive(Clone, Debug, Default)]
pub struct LoadedTsConfig {
    pub config: TsConfig,
    pub emit: EmitOptions,
    pub module_suffixes: Option<Arc<[String]>>,
    pub custom_conditions: Vec<String>,
    pub root_dirs: Vec<PathBuf>,
}

/// Return the effective emit settings and gated custom conditions from the same extends walk.
#[doc(hidden)]
pub fn load_tsconfig_with_options(
    path: &Path,
    sources: Option<&dyn crate::source_access::SourceAccess>,
) -> Result<LoadedTsConfig> {
    let found = load_tsconfig_inner(path, &mut HashSet::new(), sources, false, None)?;
    let mut config = found.inner;
    // Resolvers read `paths` targets as paths. `load_tsconfig_with_path_locations`
    // keeps them as written, for rules that quote them.
    for (_, targets) in &mut config.paths {
        for target in targets.iter_mut().filter(|target| target.contains(CONFIG_DIR)) {
            *target = expand_config_dir(target, &config.dir);
        }
    }
    let custom_conditions = if resolution_supports_custom_conditions(found.emit.resolution_mode()) {
        found.custom_conditions.unwrap_or_default()
    } else {
        Vec::new()
    };
    Ok(LoadedTsConfig {
        config,
        emit: found.emit,
        root_dirs: found.root_dirs.unwrap_or_default(),
        module_suffixes: found.module_suffixes,
        custom_conditions,
    })
}

/// Return the effective emit settings from the same extends walk.
#[doc(hidden)]
pub fn load_tsconfig_with_emit(
    path: &Path,
    sources: Option<&dyn crate::source_access::SourceAccess>,
) -> Result<(TsConfig, EmitOptions)> {
    let loaded = load_tsconfig_with_options(path, sources)?;
    Ok((loaded.config, loaded.emit))
}

/// Internal result that carries whether `paths` was *explicitly defined* (even if empty)
/// somewhere in the extends chain. This lets the extends array logic correctly apply
/// TS override semantics: a later entry that defines `paths: {}` must win over an
/// earlier entry that defines `paths: { ... }`, even though the resolved vec is empty.
struct TsConfigFound {
    emit: EmitOptions,
    missing_base: bool,
    root_dirs: Option<Vec<PathBuf>>,
    module_suffixes: Option<Arc<[String]>>,
    custom_conditions: Option<Vec<String>>,
    inner: TsConfig,
    /// `true` when `compilerOptions.paths` was present in the JSON of this config
    /// or of some config it inherited from. `false` means "not defined anywhere".
    paths_found: bool,
    locations: Option<TsConfigPathLocations>,
    /// Bases of the chain whose config was not read.
    unloaded: Vec<UnloadedBase>,
}

include!("config_conditions.rs");
include!("config_load.rs");

/// Diagnostic metadata is opt-in so ordinary resolver loads retain no locations.
pub struct TsConfigPathLocations {
    pub file: PathBuf,
    pub lines: std::collections::BTreeMap<String, usize>,
}

/// The bases are those that may hold the `paths`: none when some config
/// that was read defines them.
pub fn load_tsconfig_with_path_locations(
    path: &Path,
) -> Result<(TsConfig, Option<TsConfigPathLocations>, Vec<UnloadedBase>)> {
    load_tsconfig_with_path_locations_inner(path, None)
}

pub fn load_tsconfig_with_path_locations_from_source_store(
    path: &Path,
    sources: &dyn crate::source_access::SourceAccess,
) -> Result<(TsConfig, Option<TsConfigPathLocations>, Vec<UnloadedBase>)> {
    load_tsconfig_with_path_locations_inner(path, Some(sources))
}

fn load_tsconfig_with_path_locations_inner(
    path: &Path,
    sources: Option<&dyn crate::source_access::SourceAccess>,
) -> Result<(TsConfig, Option<TsConfigPathLocations>, Vec<UnloadedBase>)> {
    let found = load_tsconfig_inner(path, &mut HashSet::new(), sources, true, None)?;
    let unloaded = if found.paths_found {
        Vec::new()
    } else {
        found.unloaded
    };
    Ok((found.inner, found.locations, unloaded))
}
