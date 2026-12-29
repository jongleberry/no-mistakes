fn resolve_typescript_workspace_path(
    path: &Path,
    visible: &dyn VisiblePathLookup,
) -> Option<PathBuf> {
    let path = normalize_path(path);
    let file = match path.extension().and_then(|extension| extension.to_str()) {
        Some(extension) => typescript_explicit_file(&path, extension, visible),
        None => typescript_extensionless_file(&path, visible),
    };
    file.or_else(|| typescript_directory_index(&path, visible))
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
    typescript_explicit_file(&path, extension, visible)
}

fn typescript_file_exists(path: &Path, visible: &dyn VisiblePathLookup) -> bool {
    workspace_path_is_file(path, Some(visible))
}

fn typescript_explicit_file(
    base: &Path,
    extension: &str,
    visible: &dyn VisiblePathLookup,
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
        if typescript_file_exists(&candidate, visible) {
            return Some(candidate);
        }
    }
    if typescript_file_exists(base, visible) {
        return Some(base.to_path_buf());
    }
    if extension == "js" {
        let candidate = base.with_extension("jsx");
        if typescript_file_exists(&candidate, visible) {
            return Some(candidate);
        }
    }
    None
}

fn typescript_extensionless_file(
    base: &Path,
    visible: &dyn VisiblePathLookup,
) -> Option<PathBuf> {
    for extension in [".ts", ".tsx", ".d.ts", ".js", ".jsx"] {
        let mut candidate = base.as_os_str().to_os_string();
        candidate.push(extension);
        let candidate = PathBuf::from(candidate);
        if typescript_file_exists(&candidate, visible) {
            return Some(candidate);
        }
    }
    None
}

fn typescript_directory_index(
    dir: &Path,
    visible: &dyn VisiblePathLookup,
) -> Option<PathBuf> {
    for name in [
        "index.ts",
        "index.tsx",
        "index.d.ts",
        "index.js",
        "index.jsx",
    ] {
        let candidate = dir.join(name);
        if typescript_file_exists(&candidate, visible) {
            return Some(normalize_path(&candidate));
        }
    }
    None
}

// A typesVersions redirect target is exact when it names a real file: only a
// missing one falls back to source substitution probing.
fn resolve_typescript_version_target(
    path: &Path,
    visible: &dyn VisiblePathLookup,
) -> Option<PathBuf> {
    let path = normalize_path(path);
    if path.extension().is_some() && typescript_file_exists(&path, visible) {
        return Some(path);
    }
    resolve_typescript_workspace_path(&path, visible)
}
