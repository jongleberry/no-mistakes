/// Declaration-file and script-file scope derived from a single `tsconfig.json`
/// for lazy ambient `declare module` lookup.
#[doc(hidden)]
pub struct TsConfigDeclarationScope {
    config_dir: PathBuf,
    matcher: ConfigMatcher,
    explicit_files: Vec<PathBuf>,
    walk_roots: Vec<PathBuf>,
    include_node_modules: bool,
    types: Option<Vec<String>>,
    type_roots: Option<Vec<PathBuf>>,
    module_detection_force: bool,
    solution_references: Vec<PathBuf>,
}

/// Reason a tsconfig could not be loaded completely for ambient lookup.
#[doc(hidden)]
#[derive(Clone, Debug)]
pub struct TsConfigScopeError {
    pub file: PathBuf,
    pub message: String,
}

impl TsConfigDeclarationScope {
    #[doc(hidden)]
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }
    #[doc(hidden)]
    pub fn explicit_files(&self) -> &[PathBuf] {
        &self.explicit_files
    }
    #[doc(hidden)]
    pub fn walk_roots(&self) -> &[PathBuf] {
        &self.walk_roots
    }
    #[doc(hidden)]
    pub fn types(&self) -> Option<&[String]> {
        self.types.as_deref()
    }
    #[doc(hidden)]
    pub fn module_detection_force(&self) -> bool {
        self.module_detection_force
    }
    #[doc(hidden)]
    pub fn type_roots(&self) -> Option<&[PathBuf]> {
        self.type_roots.as_deref()
    }
    #[doc(hidden)]
    pub fn solution_references(&self) -> &[PathBuf] {
        &self.solution_references
    }

    #[doc(hidden)]
    pub fn owns_ts_source(&self, path: &Path) -> bool {
        is_ts_only_source(path) && self.matcher.owns_source(path)
    }

    #[doc(hidden)]
    pub fn owns_importer(&self, path: &Path) -> bool {
        self.matcher.owns_source(path)
    }

    #[doc(hidden)]
    pub fn skips_dir(&self, dir: &Path, is_root: bool) -> bool {
        if is_root {
            return false;
        }
        let name = dir.file_name();
        name == Some(std::ffi::OsStr::new(".git"))
            || (!self.include_node_modules && name == Some(std::ffi::OsStr::new("node_modules")))
            || self.matcher.excludes_subtree(dir)
    }
}

/// Load the TypeScript sources, walk roots, `types`/`typeRoots`, and solution
/// references covered by `tsconfig_path`.
#[doc(hidden)]
pub fn load_tsconfig_declaration_scope(
    root: &Path,
    tsconfig_path: &Path,
    sources: &dyn crate::source_access::SourceAccess,
    workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
) -> Result<TsConfigDeclarationScope, TsConfigScopeError> {
    let path = normalize_path(tsconfig_path);
    let mut builder = CatalogBuilder::new(
        root,
        std::slice::from_ref(&path),
        std::slice::from_ref(&path),
        Some(sources),
        Some(workspace),
    );
    let effective = builder
        .load_effective(&path)
        .map_err(|message| TsConfigScopeError {
            file: path.clone(),
            message,
        })?;
    if effective.missing_base {
        let message = builder
            .diagnostics
            .iter()
            .find(|diag| matches!(diag.kind, TsConfigDiagnosticKind::InvalidExtends))
            .or_else(|| builder.diagnostics.first())
            .map(|diag| diag.detail.clone())
            .unwrap_or_else(|| "extended tsconfig could not be loaded".to_owned());
        return Err(TsConfigScopeError {
            file: path,
            message,
        });
    }
    let matcher = effective.matcher();
    let solution_references = if effective.files.as_ref().is_some_and(BTreeSet::is_empty)
        && effective.includes.as_ref().is_none_or(Vec::is_empty)
        && !effective.references.is_empty()
    {
        effective
            .references
            .iter()
            .map(|reference| normalize_path(reference))
            .collect()
    } else {
        Vec::new()
    };
    let mut explicit_files = Vec::new();
    if let Some(files) = &effective.files {
        // TypeScript `files` bypasses `exclude`.
        explicit_files.extend(
            files
                .iter()
                .filter(|file| is_ts_only_source(file))
                .map(|file| normalize_path(file)),
        );
    }
    let mut walk_roots = Vec::new();
    if let Some(includes) = &effective.includes {
        collect_include_targets(includes, &matcher, &mut explicit_files, &mut walk_roots);
    } else if effective.files.is_none() {
        walk_roots.push(normalize_path(&effective.dir));
    }
    explicit_files.sort();
    explicit_files.dedup();
    let include_node_modules = effective
        .includes
        .as_ref()
        .is_some_and(|rules| rules.iter().any(|rule| rule.value.contains("node_modules")));
    Ok(TsConfigDeclarationScope {
        config_dir: normalize_path(&effective.dir),
        matcher,
        explicit_files,
        walk_roots: collapse_walk_roots(walk_roots),
        include_node_modules,
        types: effective.type_options.types.flatten(),
        type_roots: effective.type_options.type_roots.flatten(),
        module_detection_force: effective.type_options.module_detection_force == Some(true),
        solution_references,
    })
}

fn collect_include_targets(
    includes: &[PatternInput],
    matcher: &ConfigMatcher,
    explicit_files: &mut Vec<PathBuf>,
    walk_roots: &mut Vec<PathBuf>,
) {
    for PatternInput { base, value } in includes {
        let clean = RepoPath::slash_portable_display(Path::new(value));
        let clean = clean.trim_start_matches("./");
        if let Some(wild) = clean.find(['*', '?', '[', '{']) {
            let prefix = &clean[..wild];
            let dir_part = prefix.rsplit_once('/').map_or("", |(dir, _)| dir);
            walk_roots.push(normalize_path(&base.join(dir_part)));
            continue;
        }
        let full = normalize_path(&base.join(clean));
        if is_ts_only_source(&full) {
            // Literal `include` entries still respect `exclude` and `outDir`.
            if matcher.owns_source(&full) {
                explicit_files.push(full);
            }
        } else if full.extension().is_none() || full.is_dir() {
            walk_roots.push(full);
        }
    }
}

fn collapse_walk_roots(mut walk_roots: Vec<PathBuf>) -> Vec<PathBuf> {
    walk_roots.sort_by_key(|dir| (path_depth(dir), dir.clone()));
    let mut collapsed = Vec::new();
    for dir in walk_roots {
        if !collapsed
            .iter()
            .any(|existing: &PathBuf| os_path_starts_with(&dir, existing))
        {
            collapsed.push(dir);
        }
    }
    collapsed
}
