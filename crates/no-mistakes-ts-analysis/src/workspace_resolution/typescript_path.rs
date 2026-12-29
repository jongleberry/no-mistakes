fn resolve_typescript_workspace_path(
    path: &Path,
    visible: &dyn VisiblePathLookup,
) -> Option<PathBuf> {
    legacy_file(path, visible, FilePass::Types)
        .or_else(|| legacy_file(path, visible, FilePass::JavaScript))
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

impl FilePass {
    fn accepts(self, file: &Path, visible: &dyn VisiblePathLookup) -> bool {
        is_javascript_target(file) == matches!(self, Self::JavaScript)
            && workspace_path_is_file(file, Some(visible))
    }
}

fn legacy_file(
    path: &Path,
    visible: &dyn VisiblePathLookup,
    pass: FilePass,
) -> Option<PathBuf> {
    let path = normalize_path(path);
    let accepts = |file: &Path| pass.accepts(file, visible);
    let file = if has_typescript_extension(&path) {
        typescript_explicit_file(&path, &accepts)
    } else {
        // In user.service the dot belongs to the basename. Keep a literal
        // match ahead of suffix probes, and never strip the dotted stem.
        (path.extension().is_some() && accepts(&path))
            .then(|| path.clone())
            .or_else(|| typescript_extensionless_file(&path, &accepts))
    };
    file.or_else(|| typescript_directory_index(&path, &accepts))
}

// Package `exports`/`imports` targets are exact file paths: TypeScript rewrites
// a `.js`-family extension to its sources but never probes extensionless
// targets or directory indexes the way legacy subpath resolution does.
fn resolve_typescript_export_target(
    path: &Path,
    visible: &dyn VisiblePathLookup,
    pass: FilePass,
) -> Option<PathBuf> {
    typescript_explicit_file(&normalize_path(path), &|file| pass.accepts(file, visible))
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
