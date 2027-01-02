/// A stable, machine-readable problem found while constructing or selecting
/// the request-local TypeScript configuration catalog, or while reading the
/// source files, manifests and launch folders behind a dependency graph.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct TsConfigDiagnostic {
    pub kind: TsConfigDiagnosticKind,
    pub config: Option<PathBuf>,
    pub file: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    pub detail: String,
    pub candidates: Vec<PathBuf>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TsConfigDiagnosticKind {
    AmbiguousOwnership,
    InvalidConfig,
    InvalidExtends,
    InvalidReference,
    UnresolvedPlaywrightProjects,
    PlaywrightNavigationLimit,
    SourceParseError,
    UnanalyzableGoSource,
    UnreadableSource,
    UnreadRustInclude,
    UnconfiguredLanguage,
    UnreadableLaunchFolder,
    ComputedImport,
    JsdocImport,
    UnplacedRustName,
    UnprovenPythonReceiver,
    OmittedServerRoute,
    DotnetMsbuildFallback,
    DeletedEntrypoint,
    MissingTraversalRoot,
    UnknownTypesVersion,
    SwiftManifestIncomplete,
    SwiftXcodeIncomplete,
    EmptyQueueGlob,
    UnreadableMarkdown,
    BuildOutputImportsSkipped,
    IncompleteCheckout,
    AngularConfigUnreadable,
}
impl TsConfigDiagnostic {
    #[doc(hidden)]
    pub fn config(kind: TsConfigDiagnosticKind, config: &Path, detail: impl Into<String>) -> Self {
        Self {
            kind,
            config: Some(config.to_path_buf()),
            file: None,
            line: None,
            detail: detail.into(),
            candidates: Vec::new(),
        }
    }
}
/// The configuration selected for an importing source file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TsConfigProvenance {
    pub importer: PathBuf,
    pub config: Option<PathBuf>,
    pub forced: bool,
}

/// Request-scoped, deterministic TypeScript configuration ownership.
#[doc(hidden)]
pub struct TsConfigCatalog {
    direct_inputs: ConfigInputMap,
    configs: Vec<CatalogConfig>,
    ownership_by_dir: crate::fx::FxHashMap<PathBuf, Vec<usize>>,
    fallback_by_dir: crate::fx::FxHashMap<PathBuf, Vec<usize>>,
    unrestricted_ownership: Vec<usize>,
    broken_dirs: Vec<PathBuf>,
    held: Vec<HeldConfig>,
    empty: TsConfig,
    forced: bool,
    covering_ownership: bool,
    has_emit_layouts: bool,
    has_linked_configs: bool,
    build_diagnostics: BTreeSet<TsConfigDiagnostic>,
    diagnostics: Mutex<BTreeSet<TsConfigDiagnostic>>,
    runtime_diagnostics_gate: Mutex<()>,
}

struct OwnershipIndexes {
    ownership_by_dir: crate::fx::FxHashMap<PathBuf, Vec<usize>>,
    fallback_by_dir: crate::fx::FxHashMap<PathBuf, Vec<usize>>,
    unrestricted_ownership: Vec<usize>,
}

fn ownership_indexes(configs: &[CatalogConfig]) -> OwnershipIndexes {
    let mut ownership_by_dir = crate::fx::fx_map_with_capacity(configs.len());
    let mut fallback_by_dir = crate::fx::fx_map_with_capacity(configs.len());
    let mut unrestricted_ownership = Vec::new();
    for (index, config) in configs.iter().enumerate() {
        fallback_by_dir
            .entry(config.matcher.real_dir.clone())
            .or_insert_with(Vec::new)
            .push(index);
        if config.ancestor_only && config.matcher.linked.is_none() {
            ownership_by_dir.entry(config.matcher.real_dir.clone()).or_insert_with(Vec::new).push(index);
        } else {
            unrestricted_ownership.push(index);
        }
    }
    OwnershipIndexes { ownership_by_dir, fallback_by_dir, unrestricted_ownership }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PossibleBundler {
    suffix: bool,
    json: bool,
}

struct CatalogConfig {
    emit: EmitOptions,
    path: PathBuf,
    config: TsConfig,
    matcher: ConfigMatcher,
    module_suffixes: Option<Arc<[String]>>,
    custom_conditions: Vec<String>,
    possible_custom_conditions: Vec<String>,
    // Synthetic configs and unresolved defaults have no known mode.
    configured: bool,
    module_resolution: Option<String>,
    module: Option<String>,
    resolves_json: bool,
    possible_bundler: Option<PossibleBundler>,
    verbatim_module_syntax: bool,
    identity: Vec<PathBuf>,
    references: Vec<PathBuf>,
    linked_dirs: Vec<PathBuf>,
    implicit_emit: Option<ImplicitEmit>,
    emit_layout: Option<EmitLayout>,
    ancestor_only: bool,
    /// The legacy catalog loads this candidate root or reachable reference.
    rooted: bool,
}

impl CatalogConfig {
    fn forced(path: PathBuf, config: TsConfig, effective: Option<EffectiveConfig>) -> Self {
        let matcher = ConfigMatcher::all(config.dir.clone());
        let verbatim_module_syntax = effective.as_ref().is_some_and(EffectiveConfig::verbatim_module_syntax);
        let custom_conditions = effective.as_ref().map(EffectiveConfig::effective_custom_conditions).unwrap_or_default();
        let possible_custom_conditions = effective.as_ref().map(EffectiveConfig::possible_custom_conditions).unwrap_or_default();
        let module_resolution = effective.as_ref().and_then(|c| c.module_resolution.clone().flatten());
        let resolves_json = effective.as_ref().is_some_and(EffectiveConfig::resolves_json);
        let possible_bundler = effective.as_ref().and_then(EffectiveConfig::possible_bundler);
        let configured = effective.as_ref().is_some_and(EffectiveConfig::mode_is_known);
        let implicit_emit = effective.as_ref().and_then(EffectiveConfig::implicit_emit);
        let emit_layout = effective.as_ref().and_then(EffectiveConfig::emit_layout);
        let emit = effective.as_ref().map(|c| c.emit.clone()).unwrap_or_default();
        let module_suffixes = effective.as_ref().and_then(|c| c.module_suffixes.clone());
        let module = effective.and_then(|config| config.module.flatten());
        Self { path, config, matcher, emit, configured, possible_bundler, module_suffixes, custom_conditions, possible_custom_conditions, module_resolution, module, resolves_json, verbatim_module_syntax, identity: Vec::new(), references: Vec::new(), linked_dirs: Vec::new(), implicit_emit, emit_layout, ancestor_only: false, rooted: true }
    }

    fn automatic(path: PathBuf, effective: EffectiveConfig, ancestor_only: bool, rooted: bool) -> Self {
        let config = effective.tsconfig();
        let matcher = effective.matcher();
        let module_resolution = effective.module_resolution.clone().flatten();
        let resolves_json = effective.resolves_json();
        let module = effective.module.clone().flatten();
        let verbatim_module_syntax = effective.verbatim_module_syntax();
        let custom_conditions = effective.effective_custom_conditions();
        let possible_custom_conditions = effective.possible_custom_conditions();
        let possible_bundler = effective.possible_bundler();
        let configured = effective.mode_is_known();
        let implicit_emit = effective.implicit_emit();
        let emit_layout = effective.emit_layout();
        let emit = effective.emit;
        let identity = effective.identity.into_iter().collect();
        let linked_dirs = effective.linked_dirs.into_iter().collect();
        let references = effective.references.iter().map(|reference| normalize_path(reference)).collect();
        Self { path, config, matcher, emit, configured, possible_bundler, module_suffixes: effective.module_suffixes, custom_conditions, possible_custom_conditions, module_resolution, module, resolves_json, verbatim_module_syntax, identity, references, linked_dirs, implicit_emit, emit_layout, ancestor_only, rooted }
    }

    fn owns_source(&self, file: &Path) -> bool {
        (!self.ancestor_only || self.matcher.linked.is_some() || os_path_starts_with(file, &self.matcher.real_dir))
            && self.matcher.owns_source(file)
    }
}

#[derive(Clone)]
struct ConfigMatcher {
    dir: PathBuf,
    real_dir: PathBuf,
    files: Option<BTreeSet<PathBuf>>,
    includes: Option<Vec<GlobRule>>,
    excludes: Vec<GlobRule>,
    out_dir: Option<PathBuf>,
    root_dir: Option<PathBuf>,
    allow_js: bool,
    linked: Option<Box<LinkedMatcher>>,
}

#[derive(Clone)]
struct GlobRule { base: PathBuf, matcher: globset::GlobMatcher, absolute: bool }
