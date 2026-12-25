fn find_project_config_upward(
    start: &Path,
    normalize: bool,
    mut exists: impl FnMut(&Path) -> bool,
) -> Option<PathBuf> {
    let mut current = if start.is_file() {
        start.parent()?.to_path_buf()
    } else {
        start.to_path_buf()
    };
    loop {
        for name in ["tsconfig.json", "jsconfig.json"] {
            let candidate = current.join(name);
            let candidate = if normalize {
                normalize_path(&candidate)
            } else {
                candidate
            };
            if exists(&candidate) {
                return Some(candidate);
            }
        }
        if !current.pop() {
            return None;
        }
    }
}

pub fn find_tsconfig(start: &Path) -> Option<PathBuf> {
    find_project_config_upward(start, false, |candidate| candidate.exists())
}

/// Find the nearest `tsconfig.json` (or `jsconfig.json` when absent) that is
/// present in the request's canonical visible-path candidates.
///
/// Callers should pass the candidates they already discovered for the request
/// so automatic config selection does not require a second repository scan.
#[doc(hidden)]
pub fn find_tsconfig_from_visible(start: &Path, visible_paths: &[PathBuf]) -> Option<PathBuf> {
    // A path that ends in another name cannot be a config. One that ends in
    // `..` has no name of its own.
    let configs = visible_paths
        .iter()
        .filter(|path| {
            path.file_name()
                .is_none_or(|name| name == "tsconfig.json" || name == "jsconfig.json")
        })
        .map(|path| membership_path(path))
        .collect();
    find_tsconfig_from_normalized_visible(start, &configs)
}

/// Find the nearest visible `tsconfig.json` (or `jsconfig.json` when absent)
/// from an already normalized exact membership set. This preserves
/// [`find_tsconfig_from_visible`] semantics without rescanning the request's
/// entire path inventory per ancestor.
pub fn find_tsconfig_from_normalized_visible(
    start: &Path,
    visible_paths: &crate::fx::PathSet,
) -> Option<PathBuf> {
    find_project_config_upward(start, true, |candidate| visible_paths.contains(candidate))
}

pub fn resolve_tsconfig_from_normalized_visible_and_sources(
    arg: Option<&Path>,
    root: &Path,
    visible_paths: &crate::fx::PathSet,
    sources: &dyn crate::source_access::SourceAccess,
) -> Result<TsConfig> {
    let path = if let Some(path) = arg {
        Some(no_mistakes_invocation::RepoPath::resolve_native_path(
            root, path,
        ))
    } else {
        find_tsconfig_from_normalized_visible(root, visible_paths)
    };
    load_selected_tsconfig_from_sources(path, root, sources)
}

fn load_selected_tsconfig_from_sources(
    path: Option<PathBuf>,
    root: &Path,
    sources: &dyn crate::source_access::SourceAccess,
) -> Result<TsConfig> {
    match path {
        Some(path) => load_tsconfig_from_source_store(&path, sources)
            .context(format!("loading tsconfig {}", path.display())),
        None => Ok(TsConfig {
            dir: root.to_path_buf(),
            paths: Vec::new(),
            paths_dir: root.to_path_buf(),
            base_url: None,
        }),
    }
}

/// Resolve the request's TypeScript configuration without consulting an
/// ignored auto-discovered `tsconfig.json`.
///
/// An explicit path remains authoritative, including when Git ignores it.
/// Automatic discovery is restricted to the caller's canonical visible path
/// candidates and otherwise falls back to an empty config anchored at `root`.
#[doc(hidden)]
pub fn resolve_tsconfig_from_visible(
    arg: Option<&Path>,
    root: &Path,
    visible_paths: &[PathBuf],
) -> Result<TsConfig> {
    if let Some(path) = arg {
        let path = no_mistakes_invocation::RepoPath::resolve_native_path(root, path);
        return load_tsconfig(&path).context(format!("loading tsconfig {}", path.display()));
    }
    if let Some(candidate) = find_tsconfig_from_visible(root, visible_paths) {
        return load_tsconfig(&candidate).context(format!(
            "loading tsconfig {}",
            candidate.display()
        ));
    }
    Ok(TsConfig {
        dir: root.to_path_buf(),
        paths: Vec::new(),
        paths_dir: root.to_path_buf(),
        base_url: None,
    })
}

#[doc(hidden)]
pub fn resolve_tsconfig_from_visible_and_sources(
    arg: Option<&Path>,
    root: &Path,
    visible_paths: &[PathBuf],
    sources: &dyn crate::source_access::SourceAccess,
) -> Result<TsConfig> {
    let path = if let Some(path) = arg {
        Some(no_mistakes_invocation::RepoPath::resolve_native_path(
            root, path,
        ))
    } else {
        find_tsconfig_from_visible(root, visible_paths)
    };
    load_selected_tsconfig_from_sources(path, root, sources)
}

/// The source extensions an extensionless specifier may leave out.
pub const EXTENSIONS: &[&str] = &[
    ".mts", ".ts", ".tsx", ".mjs", ".js", ".jsx", ".cjs", ".cts", ".d.ts", ".d.mts", ".d.cts",
];

/// TypeScript source candidates for a NodeNext/ESM emitted extension.
/// Import resolution tries these before the literal file; excludes `.jsx` and declaration files,
/// which may only appear after the literal file (see `emitted_fallback_candidates`).
pub fn emitted_source_candidates(extension: &str) -> &'static [&'static str] {
    match extension {
        "mjs" => &[".mts"],
        "cjs" => &[".cts"],
        "js" => &[".ts", ".tsx"],
        _ => &[],
    }
}

/// `path`, then the TypeScript sources that emit it, in byte order. The literal
/// file comes first, because a URL names a file and does not resolve a module.
/// Graph edges lead to every one that exists: a build can leave both on disk.
pub fn emitted_module_paths(path: &Path) -> Vec<PathBuf> {
    let extension = path.extension().and_then(|extension| extension.to_str());
    let sources = emitted_source_candidates(extension.unwrap_or_default());
    std::iter::once(path.to_path_buf())
        .chain(sources.iter().map(|source| path.with_extension(&source[1..])))
        .collect()
}

/// Declaration, `.jsx` and JSX source fallbacks for a NodeNext/ESM emitted extension.
/// Tried only when neither a TypeScript source nor the literal file exists,
/// so a literal emitted file always takes priority over these fallbacks.
pub fn emitted_fallback_candidates(extension: &str) -> &'static [&'static str] {
    match extension {
        "mjs" => &[".d.mts"],
        "cjs" => &[".d.cts"],
        "js" => &[".jsx", ".d.ts"],
        "jsx" => &[".tsx", ".ts", ".d.ts"],
        _ => &[],
    }
}
/// Resolve `specifier` (as it appears in an import in `importing_file`) to an
/// absolute path on disk. Returns `None` for bare npm specifiers or if no file
/// is found.
///
/// Resolution order:
/// 1. Relative (`./` or `../`): join with importer's directory, try extension candidates.
/// 2. tsconfig path alias: match against `paths` map, substitute capture, try candidates.
/// 3. None.
pub fn resolve_import(
    specifier: &str,
    importing_file: &Path,
    tsconfig: &TsConfig,
) -> Option<PathBuf> {
    ImportResolver::new(tsconfig)
        .without_cache()
        .resolve(specifier, importing_file)
}
