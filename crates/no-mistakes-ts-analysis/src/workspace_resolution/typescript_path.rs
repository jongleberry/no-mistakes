fn resolve_typescript_workspace_path(
    path: &Path,
    files: TypeScriptFiles<'_>,
) -> Option<PathBuf> {
    legacy_file(path, files, FilePass::Types)
        .or_else(|| legacy_file(path, files, FilePass::JavaScript))
}

#[derive(Clone, Copy)]
enum FilePass {
    Types,
    JavaScript,
}

fn is_javascript_target(file: &Path) -> bool {
    matches!(
        file.extension().and_then(|ext| ext.to_str()),
        Some("js" | "jsx" | "mjs" | "cjs")
    )
}

#[derive(Clone, Copy)]
struct TypeScriptFiles<'a> {
    visible: &'a dyn VisiblePathLookup,
    suffixes: Option<&'a [String]>,
    missing: Option<&'a dyn Fn(&Path)>,
}

impl TypeScriptLoad<'_> {
    fn files<'a>(&'a self, visible: &'a dyn VisiblePathLookup) -> TypeScriptFiles<'a> {
        TypeScriptFiles { visible, suffixes: self.suffixes, missing: self.missing }
    }
}

impl TypeScriptFiles<'_> {
    // TypeScript 6 accepts a manifest's explicit TS file literally. A
    // package subpath written by the caller still uses extension probing.
    fn manifest(mut self, path: &Path) -> Self {
        if self.suffixes.is_some() && has_typescript_extension(path) && !is_javascript_target(path) {
            self.suffixes = None;
        }
        self
    }

    fn resolve(
        self,
        pass: FilePass,
        resolve: impl FnOnce(&dyn Fn(&Path) -> bool) -> Option<PathBuf>,
    ) -> Option<PathBuf> {
        if self.suffixes.is_none() && self.missing.is_none() {
            return resolve(&|file| {
                is_javascript_target(file) == matches!(pass, FilePass::JavaScript)
                    && workspace_path_is_file(file, Some(self.visible))
            });
        }
        let accepts = |file: &Path| {
            let exists = workspace_path_is_file(file, Some(self.visible));
            if !exists {
                if let Some(visit) = self.missing {
                    visit(file);
                }
            }
            exists
        };
        let winner = std::cell::Cell::new(None);
        let original = resolve(&|file| {
            if is_javascript_target(file) != matches!(pass, FilePass::JavaScript) {
                return false;
            }
            let Some(suffixes) = self.suffixes else {
                return accepts(file);
            };
            let candidate = crate::ts_resolver::probe_module_suffixes(file, suffixes, accepts);
            let found = candidate.is_some();
            winner.set(candidate);
            found
        });
        winner.into_inner().or(original)
    }
}

fn legacy_file(
    path: &Path,
    files: TypeScriptFiles<'_>,
    pass: FilePass,
) -> Option<PathBuf> {
    files.resolve(pass, |accepts| legacy_candidate(path, accepts))
}

fn legacy_candidate(path: &Path, accepts: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    let path = normalize_path(path);
    let file = if has_typescript_extension(&path) {
        typescript_explicit_file(&path, accepts)
    } else {
        // In user.service the dot belongs to the basename. Keep a literal
        // match ahead of suffix probes, and never strip the dotted stem.
        (path.extension().is_some() && accepts(&path))
            .then(|| path.clone())
            .or_else(|| typescript_extensionless_file(&path, accepts))
    };
    file.or_else(|| typescript_directory_index(&path, accepts))
}

// Package `exports`/`imports` targets are exact file paths: TypeScript rewrites
// a `.js`-family extension to its sources but never probes extensionless
// targets or directory indexes the way legacy subpath resolution does.
fn resolve_typescript_export_target(
    path: &Path,
    files: TypeScriptFiles<'_>,
    pass: FilePass,
) -> Option<PathBuf> {
    files.manifest(path).resolve(pass, |accepts| {
        typescript_explicit_file(&normalize_path(path), accepts)
    })
}

fn typescript_explicit_file(
    base: &Path,
    accepts: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let extension = base.extension()?.to_str()?;
    let substitutions: &[&str] = match extension {
        "js" => &[".ts", ".tsx", ".d.ts"],
        "mjs" => &[".mts", ".d.mts"],
        "cjs" => &[".cts", ".d.cts"],
        "jsx" => &[".tsx", ".ts", ".d.ts"],
        _ => &[],
    };
    for substitution in substitutions {
        let candidate = base.with_extension(&substitution[1..]);
        if accepts(&candidate) {
            return Some(candidate);
        }
    }
    if accepts(base) {
        return Some(base.to_path_buf());
    }
    if extension == "js" {
        let candidate = base.with_extension("jsx");
        if accepts(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn typescript_extensionless_file(
    base: &Path,
    accepts: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    for extension in [".ts", ".tsx", ".d.ts", ".js", ".jsx"] {
        let mut candidate = base.as_os_str().to_os_string();
        candidate.push(extension);
        let candidate = PathBuf::from(candidate);
        if accepts(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn typescript_directory_index(
    dir: &Path,
    accepts: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    for name in [
        "index.ts",
        "index.tsx",
        "index.d.ts",
        "index.js",
        "index.jsx",
    ] {
        let candidate = dir.join(name);
        if accepts(&candidate) {
            return Some(normalize_path(&candidate));
        }
    }
    None
}
