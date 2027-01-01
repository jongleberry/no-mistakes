/// The config that an `extends` naming a package stands for, searching
/// `node_modules` upward from the folder of the config that extends it.
fn resolve_package_extends(
    dir: &Path,
    raw: &str,
    sources: Option<&dyn crate::source_access::SourceAccess>,
) -> Result<PathBuf, String> {
    for searched in dir.ancestors() {
        if let Some(found) = package_config_in(&searched.join("node_modules"), raw, sources) {
            return Ok(where_the_package_is(found, searched));
        }
    }
    Err(format!("cannot resolve npm tsconfig package '{raw}' from {}{}", dir.display(), pnp_archive_hint(dir)))
}

// A loader identifies the layout, but cannot prove which dependencies are installed.
fn pnp_archive_hint(dir: &Path) -> &'static str {
    if dir.ancestors().any(|base| base.join(".pnp.cjs").is_file()) {
        ". no-mistakes cannot read Yarn PnP archives. Make the preset available in node_modules"
    } else {
        ""
    }
}

fn package_config_in(
    node_modules: &Path,
    raw: &str,
    sources: Option<&dyn crate::source_access::SourceAccess>,
) -> Option<PathBuf> {
    let parsed = package_name_and_subpath(raw);
    let pkg_dir = parsed.as_ref().map(|(name, _)| node_modules.join(name));
    let pkg_manifest = pkg_dir.as_deref().and_then(|dir| manifest(dir, sources));
    if let (Some((_, subpath)), Some(package), Some(manifest)) =
        (&parsed, pkg_dir.as_deref(), pkg_manifest.as_deref())
    {
        if let Some(exported) = exported_config(package, manifest, subpath.as_deref()) {
            return Some(exported);
        }
    }
    let candidate = node_modules.join(raw);
    if !candidate.exists() {
        let json = with_json_suffix(candidate);
        return json.exists().then_some(json);
    }
    if !candidate.is_dir() {
        return Some(candidate);
    }
    let dir_manifest = if pkg_dir.as_deref() == Some(candidate.as_path()) {
        pkg_manifest
    } else {
        manifest(&candidate, sources)
    };
    let field = dir_manifest
        .and_then(|package| package.get("tsconfig")?.as_str().map(str::to_owned));
    Some(match field {
        Some(tsconfig) => resolve_extended_config(&candidate, &tsconfig),
        None => candidate.join("tsconfig.json"),
    })
}

/// The file that the package's `exports` map gives for `subpath` (the package
/// root when `None`), with the conditions of `require` as TypeScript uses them
/// here. Without such a file, the files of the package are searched.
fn exported_config(
    package: &Path,
    manifest: &serde_json::Value,
    subpath: Option<&str>,
) -> Option<PathBuf> {
    let exports = manifest.get("exports")?;
    let require = WorkspaceLoadKind::Require;
    let target = match subpath {
        Some(subpath) => resolve_export_subpath_for_load(exports, subpath, require),
        None => exports_to_entry_path_for_load(exports, require),
    }?;
    let config = normalize_path(&package.join(target));
    config.is_file().then_some(config)
}

fn manifest(
    package: &Path,
    sources: Option<&dyn crate::source_access::SourceAccess>,
) -> Option<Arc<serde_json::Value>> {
    let path = package.join("package.json");
    match sources {
        Some(sources) => sources.parse_json_path(&path).ok(),
        None => {
            let content = std::fs::read_to_string(&path).ok()?;
            crate::source_access::parse_manifest_json(&content)
                .ok()
                .map(Arc::new)
        }
    }
}

/// TypeScript reads a linked package where it really is, so its relative values
/// and its own dependencies start there. The result keeps the spelling of the
/// searched folder, which may itself be behind a link.
fn where_the_package_is(found: PathBuf, searched: &Path) -> PathBuf {
    let Ok(real) = found.canonicalize() else {
        return found;
    };
    searched
        .ancestors()
        .find_map(|ancestor| {
            let ancestor_real = ancestor.canonicalize().ok()?;
            Some(ancestor.join(real.strip_prefix(ancestor_real).ok()?))
        })
        .unwrap_or(found)
}

/// Whether the package of `raw` is there, even if the config that `raw` names in
/// it is not.
fn package_is_installed(dir: &Path, raw: &str) -> bool {
    package_name_and_subpath(raw).is_some_and(|(name, _)| {
        dir.ancestors()
            .any(|searched| searched.join("node_modules").join(&name).is_dir())
    })
}
