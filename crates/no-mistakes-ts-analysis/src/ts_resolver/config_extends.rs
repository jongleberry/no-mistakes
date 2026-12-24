/// A package named by `extends` whose config was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnloadedPackage {
    pub specifier: String,
    /// `false` when no `node_modules` holds the package.
    pub installed: bool,
}

/// `extends` may be a string (pre-TS 5.0) or an array of strings (TS 5.0+).
fn extends_list<'a>(config: &'a serde_json::Value, path: &Path) -> Result<Vec<&'a str>> {
    match config.get("extends") {
        None => Ok(vec![]),
        Some(serde_json::Value::String(s)) => Ok(vec![s.as_str()]),
        Some(serde_json::Value::Array(arr)) => arr
            .iter()
            .map(|item| {
                item.as_str().ok_or_else(|| {
                    anyhow::anyhow!(
                        "{} extends array contains a non-string entry; \
                         TypeScript rejects non-string extends values",
                        path.display()
                    )
                })
            })
            .collect(),
        Some(other) => anyhow::bail!(
            "{} extends must be a string or array of strings, got: {}; \
             TypeScript rejects this configuration",
            path.display(),
            other
        ),
    }
}

/// One `extends` entry of the config being loaded.
struct Extends<'a> {
    path: &'a Path,
    dir: &'a Path,
    raw: &'a str,
}

/// The base that `entry` names, or `None` for a package that is left out: the
/// config may have its own `paths`, or get them from another entry.
fn load_base(
    entry: &Extends<'_>,
    visited: &mut std::collections::HashSet<PathBuf>,
    sources: Option<&dyn crate::source_access::SourceAccess>,
    locate_paths: bool,
    config_dir: &Path,
    unloaded: &mut Vec<UnloadedPackage>,
) -> Result<Option<TsConfigFound>> {
    let Extends { path, dir, raw } = *entry;
    if raw.starts_with('.') || Path::new(raw).is_absolute() {
        let base_path = normalize_path(&dir.join(raw));
        let base_path = if base_path.is_dir() {
            base_path.join("tsconfig.json")
        } else if base_path.extension().is_none() {
            base_path.with_extension("json")
        } else {
            base_path
        };
        return load_tsconfig_inner(&base_path, visited, sources, locate_paths, Some(config_dir))
            .context(format!("loading extended tsconfig {}", base_path.display()))
            .map(Some);
    }
    if raw.starts_with(CONFIG_DIR) {
        eprintln!(
            "warning: {} extends '{raw}', which is not followed; its path aliases are not used",
            path.display()
        );
        return Ok(None);
    }
    // A package that cannot be used must not stop the load.
    let failure = match resolve_package_extends(dir, raw) {
        // A failed load leaves its files in the set, so it gets a copy.
        Ok(base_path) => match load_tsconfig_inner(
            &base_path,
            &mut visited.clone(),
            sources,
            locate_paths,
            Some(config_dir),
        ) {
            Ok(base) => return Ok(Some(base)),
            Err(error) => Some(format!("{error:#}")),
        },
        Err(error) => package_is_installed(dir, raw).then_some(error),
    };
    match &failure {
        Some(error) => eprintln!(
            "warning: {} extends npm package '{raw}', which could not be loaded; \
             its path aliases are not used: {error}",
            path.display()
        ),
        None => eprintln!(
            "warning: {} extends npm package '{raw}', which is not installed; \
             path aliases from that package cannot be resolved",
            path.display()
        ),
    }
    unloaded.push(UnloadedPackage {
        specifier: raw.to_string(),
        installed: failure.is_some(),
    });
    Ok(None)
}
