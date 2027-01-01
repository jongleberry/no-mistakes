type ConfigPathMappings = (Vec<(String, Vec<String>)>, PathBuf);
#[derive(Clone)]
#[doc(hidden)]
pub struct EffectiveConfig {
    dir: PathBuf,
    /// The folder `${configDir}` names; `dir` unless this config is a base.
    config_dir: PathBuf,
    /// Whether this config or one of its bases holds `${configDir}`.
    uses_config_dir: bool,
    paths: Option<ConfigPathMappings>,
    base_url: Option<PathBuf>,
    pub files: Option<BTreeSet<PathBuf>>,
    pub includes: Option<Vec<PatternInput>>,
    pub excludes: Option<Vec<PatternInput>>,
    pub allow_js: Option<bool>,
    default_allow_js: bool,
    pub out_dir: Option<PathBuf>,
    pub root_dir: Option<Option<PathBuf>>,
    composite: Option<bool>,
    no_emit: Option<bool>,
    emit_declaration_only: Option<bool>,
    jsx_preserve: Option<bool>,
    module_suffixes: Option<Arc<[String]>>,
    custom_conditions: Option<Vec<String>>,
    custom_conditions_shadowed: bool,
    pub module_resolution: Option<Option<String>>,
    module: Option<Option<String>>,
    missing_base: bool,
    module_shadowed: bool,
    json_shadowed: bool,
    resolve_json: Option<Option<bool>>,
    emit: EmitOptions,
    verbatim_module_syntax: Option<bool>,
    pub references: Vec<PathBuf>,
    linked_dirs: BTreeSet<PathBuf>,
    identity: BTreeSet<PathBuf>,
}
#[derive(Clone)]
#[doc(hidden)]
pub struct PatternInput {
    base: PathBuf,
    value: String,
}
impl EffectiveConfig {
    #[doc(hidden)]
    pub fn new(path: PathBuf, dir: PathBuf) -> Self {
        let default_allow_js = path.file_name() == Some(std::ffi::OsStr::new("jsconfig.json"));
        let mut identity = BTreeSet::new();
        identity.insert(path);
        Self {
            config_dir: dir.clone(),
            uses_config_dir: false,
            dir,
            paths: None,
            base_url: None,
            files: None,
            includes: None,
            excludes: None,
            allow_js: None,
            default_allow_js,
            out_dir: None,
            root_dir: None,
            composite: None,
            no_emit: None,
            emit_declaration_only: None,
            jsx_preserve: None,
            module_suffixes: None,
            custom_conditions: None,
            custom_conditions_shadowed: false,
            module_resolution: None,
            module: None,
            missing_base: false,
            module_shadowed: false,
            json_shadowed: false,
            resolve_json: None,
            emit: EmitOptions::default(),
            verbatim_module_syntax: None,
            references: Vec::new(),
            linked_dirs: BTreeSet::new(),
            identity,
        }
    }
    fn missing_base(&mut self) {
        self.emit.missing_base();
        self.missing_base = true;
        // Keep the last readable module and conditions for test-plan recall,
        // mirroring node_module_mode. Neither is confirmed across this gap.
        self.module_shadowed = true;
        self.custom_conditions_shadowed = true;
        // A missing base can enable JSON even with a known resolution mode.
        // Keep the readable value for confirmed edges until a later setting wins.
        self.json_shadowed = self.resolve_json.flatten() != Some(true);
        self.module_resolution = None;
    }
    fn module_for_resolution(&self) -> &Option<Option<String>> {
        if self.module_shadowed { &None } else { &self.module }
    }
    fn mode_is_known(&self) -> bool {
        no_mistakes_ts_facts::module_resolution::mode_is_known(
            self.missing_base, self.module_for_resolution(), &self.module_resolution,
        )
    }
    fn inherit(&mut self, base: Self) {
        if base.missing_base { self.missing_base(); }
        self.emit.overlay(base.emit);
        if base.paths.is_some() { self.paths = base.paths; }
        if base.base_url.is_some() { self.base_url = base.base_url; }
        if base.files.is_some() { self.files = base.files; }
        if base.includes.is_some() { self.includes = base.includes; }
        if base.excludes.is_some() { self.excludes = base.excludes; }
        if base.allow_js.is_some() { self.allow_js = base.allow_js; }
        if base.out_dir.is_some() { self.out_dir = base.out_dir; }
        if base.root_dir.is_some() { self.root_dir = base.root_dir; }
        if base.composite.is_some() { self.composite = base.composite; }
        if base.no_emit.is_some() { self.no_emit = base.no_emit; }
        if base.emit_declaration_only.is_some() { self.emit_declaration_only = base.emit_declaration_only; }
        if base.jsx_preserve.is_some() { self.jsx_preserve = base.jsx_preserve; }
        if base.module_suffixes.is_some() {
            self.module_suffixes = base.module_suffixes;
        }
        if base.custom_conditions.is_some() {
            self.custom_conditions = base.custom_conditions;
            self.custom_conditions_shadowed = base.custom_conditions_shadowed;
        }
        if base.module_resolution.is_some() { self.module_resolution = base.module_resolution; }
        if base.resolve_json.is_some() {
            self.resolve_json = base.resolve_json;
            self.json_shadowed = base.json_shadowed;
        }
        if base.module.is_some() {
            self.module = base.module;
            self.module_shadowed = base.module_shadowed;
        }
        if base.verbatim_module_syntax.is_some() { self.verbatim_module_syntax = base.verbatim_module_syntax; }
        self.uses_config_dir |= base.uses_config_dir;
        self.linked_dirs.extend(base.linked_dirs);
        self.identity.extend(base.identity);
        // TypeScript does not inherit `references` through `extends`.
    }
    #[doc(hidden)]
    pub fn tsconfig(&self) -> TsConfig {
        let (paths, paths_dir) = self.paths.clone().unwrap_or((Vec::new(), self.dir.clone()));
        TsConfig { dir: self.dir.clone(), paths, paths_dir, base_url: self.base_url.clone() }
    }

    fn possible_bundler(&self) -> Option<PossibleBundler> {
        let suffix = !self.mode_is_known();
        (suffix || self.json_shadowed).then_some(PossibleBundler {
            suffix,
            json: self.json_shadowed || self.resolve_json.flatten() != Some(false),
        })
    }

    fn resolved_mode(&self) -> Option<&str> {
        self.mode_is_known().then(|| {
            no_mistakes_ts_facts::module_resolution::effective_mode(
                self.module_for_resolution()
                    .as_ref()
                    .and_then(|value| value.as_deref()),
                self.module_resolution
                    .as_ref()
                    .and_then(|value| value.as_deref()),
            )
        })
    }

    fn resolves_json(&self) -> bool {
        let module = self.module_for_resolution().as_ref().and_then(|value| value.as_deref());
        self.resolve_json.flatten().unwrap_or_else(|| {
            matches!(module, Some("node20" | "nodenext"))
                || self.resolved_mode() == Some("bundler")
        })
    }

    fn verbatim_module_syntax(&self) -> bool {
        self.verbatim_module_syntax.unwrap_or(false)
    }

    fn matcher(&self) -> ConfigMatcher {
        let excludes = self.excludes.clone().unwrap_or_else(|| default_excludes(&self.dir));
        ConfigMatcher {
            dir: self.dir.clone(),
            real_dir: real_path(&self.dir).unwrap_or(self.dir.clone()),
            files: self.files.clone(),
            includes: self.includes.as_ref().map(|rules| {
                rules.iter().filter_map(|rule| GlobRule::new(&rule.base, &rule.value)).collect()
            }),
            excludes: excludes.into_iter().filter_map(|rule| GlobRule::new(&rule.base, &rule.value)).collect(),
            out_dir: self.out_dir.clone(),
            root_dir: self.root_dir.clone().flatten(),
            allow_js: self.allow_js.unwrap_or(self.default_allow_js),
            linked: None,
        }
    }
}

include!("catalog_config_apply.rs");
include!("catalog_config_values.rs");
