/// The config that an `extends` naming a package stands for, searching
/// `node_modules` upward from the folder of the config that extends it.
fn resolve_package_extends(dir: &Path, raw: &str) -> Result<PathBuf, String> {
    for searched in dir.ancestors() {
        if let Some(found) = package_config_in(&searched.join("node_modules"), raw) {
            return Ok(where_the_package_is(found, searched));
        }
    }
    Err(format!("cannot resolve npm tsconfig package '{raw}' from {}", dir.display()))
}

fn package_config_in(node_modules: &Path, raw: &str) -> Option<PathBuf> {
    let candidate = node_modules.join(raw);
    if !candidate.exists() {
        let json = candidate.with_extension("json");
        return json.exists().then_some(json);
    }
    if !candidate.is_dir() {
        return Some(candidate);
    }
    let field = std::fs::read_to_string(candidate.join("package.json"))
        .ok()
        .and_then(|content| serde_json::from_str::<serde_json::Value>(&content).ok())
        .and_then(|package| package.get("tsconfig")?.as_str().map(str::to_owned));
    Some(match field {
        Some(tsconfig) => resolve_extended_config(&candidate, &tsconfig),
        None => candidate.join("tsconfig.json"),
    })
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
    crate::workspace_resolution::package_name_and_subpath(raw).is_some_and(|(name, _)| {
        dir.ancestors()
            .any(|searched| searched.join("node_modules").join(&name).is_dir())
    })
}
