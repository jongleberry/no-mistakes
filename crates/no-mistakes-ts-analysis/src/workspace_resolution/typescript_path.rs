fn resolve_typescript_workspace_path(
    path: &Path,
    visible: &dyn VisiblePathLookup,
) -> Option<PathBuf> {
    legacy_file(path, visible, LegacyPass::Types)
        .or_else(|| legacy_file(path, visible, LegacyPass::JavaScript))
}

#[derive(Clone, Copy)]
enum LegacyPass {
    Types,
    JavaScript,
}

fn legacy_file(
    path: &Path,
    visible: &dyn VisiblePathLookup,
    pass: LegacyPass,
) -> Option<PathBuf> {
    let path = normalize_path(path);
    let accepts = |file: &Path| {
        let javascript = matches!(
            file.extension().and_then(|ext| ext.to_str()),
            Some("js" | "jsx" | "mjs" | "cjs")
        );
        javascript == matches!(pass, LegacyPass::JavaScript) && typescript_file_exists(file, visible)
    };
    let file = match path.extension().and_then(|extension| extension.to_str()) {
        Some(extension) => typescript_explicit_file(&path, extension, &accepts),
        None => typescript_extensionless_file(&path, &accepts),
    };
    file.or_else(|| typescript_directory_index(&path, &accepts))
}

// Package `exports`/`imports` targets are exact file paths: TypeScript rewrites
// a `.js`-family extension to its sources but never probes extensionless
// targets or directory indexes the way legacy subpath resolution does.
fn resolve_typescript_export_target(
    path: &Path,
    visible: &dyn VisiblePathLookup,
) -> Option<PathBuf> {
    let path = normalize_path(path);
    let extension = path.extension().and_then(|extension| extension.to_str())?;
    typescript_explicit_file(&path, extension, &|file| typescript_file_exists(file, visible))
}

fn typescript_file_exists(path: &Path, visible: &dyn VisiblePathLookup) -> bool {
    workspace_path_is_file(path, Some(visible))
}

fn typescript_explicit_file(
    base: &Path,
    extension: &str,
    accepts: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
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
