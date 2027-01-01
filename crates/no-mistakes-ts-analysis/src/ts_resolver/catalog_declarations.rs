/// Declaration-file scope derived from a single `tsconfig.json` for lazy ambient
/// `declare module` lookup.
#[doc(hidden)]
pub struct TsConfigDeclarationScope {
    matcher: ConfigMatcher,
    explicit_files: Vec<PathBuf>,
    walk_roots: Vec<PathBuf>,
    include_node_modules: bool,
}

impl TsConfigDeclarationScope {
    #[doc(hidden)]
    pub fn explicit_files(&self) -> &[PathBuf] {
        &self.explicit_files
    }

    #[doc(hidden)]
    pub fn walk_roots(&self) -> &[PathBuf] {
        &self.walk_roots
    }

    #[doc(hidden)]
    pub fn owns_declaration(&self, path: &Path) -> bool {
        is_declaration_path(path) && self.matcher.owns_source(path)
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

/// Load the declaration files and walk roots covered by `tsconfig_path`.
/// Returns `None` when the config (or an extended base) cannot be read completely.
#[doc(hidden)]
pub fn load_tsconfig_declaration_scope(
    root: &Path,
    tsconfig_path: &Path,
    sources: &dyn crate::source_access::SourceAccess,
    workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
) -> Option<TsConfigDeclarationScope> {
    let path = normalize_path(tsconfig_path);
    let mut builder = CatalogBuilder::new(
        root,
        std::slice::from_ref(&path),
        std::slice::from_ref(&path),
        Some(sources),
        Some(workspace),
    );
    let effective = builder.load_effective(&path).ok()?;
    if effective.missing_base {
        return None;
    }
    let mut explicit_files = Vec::new();
    if let Some(files) = &effective.files {
        explicit_files.extend(
            files
                .iter()
                .filter(|file| is_declaration_path(file))
                .map(|file| normalize_path(file)),
        );
    }
    let mut walk_roots = Vec::new();
    if let Some(includes) = &effective.includes {
        collect_include_targets(includes, &mut explicit_files, &mut walk_roots);
    } else if effective.files.is_none() {
        walk_roots.push(normalize_path(&effective.dir));
    }
    explicit_files.sort();
    explicit_files.dedup();
    let include_node_modules = effective
        .includes
        .as_ref()
        .is_some_and(|rules| rules.iter().any(|rule| rule.value.contains("node_modules")));
    Some(TsConfigDeclarationScope {
        matcher: effective.matcher(),
        explicit_files,
        walk_roots: collapse_walk_roots(walk_roots),
        include_node_modules,
    })
}

fn collect_include_targets(
    includes: &[PatternInput],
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
        if is_declaration_path(&full) {
            explicit_files.push(full);
        } else if full.extension().is_none() {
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
