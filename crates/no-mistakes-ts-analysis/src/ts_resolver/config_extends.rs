/// A base named by `extends` whose config was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnloadedBase {
    pub specifier: String,
    pub reason: UnloadedBaseReason,
}

/// Why an `extends` base was left out without failing the load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnloadedBaseReason {
    /// No `node_modules` holds the package.
    PackageNotInstalled,
    /// The package is installed, but its config could not be resolved or loaded.
    PackageUnreadable,
    /// The specifier starts with `${configDir}`, which TypeScript does not expand in `extends`.
    ConfigDirExtends,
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

/// The base that `entry` names, or `None` for a base that is left out: the
/// config may have its own `paths`, or get them from another entry.
fn load_base(
    entry: &Extends<'_>,
    visited: &mut std::collections::HashSet<PathBuf>,
    sources: Option<&dyn crate::source_access::SourceAccess>,
    locate_paths: bool,
    config_dir: &Path,
    unloaded: &mut Vec<UnloadedBase>,
) -> Result<Option<TsConfigFound>> {
    let Extends { path, dir, raw } = *entry;
    if raw.starts_with('.') || Path::new(raw).is_absolute() {
        // Not `resolve_extended_config`: this loader leaves `${configDir}` as written.
        let base_path = resolve_extends_path(dir, raw);
        return load_tsconfig_inner(&base_path, visited, sources, locate_paths, Some(config_dir))
            .context(format!("loading extended tsconfig {}", base_path.display()))
            .map(Some);
    }
    if raw.starts_with(CONFIG_DIR) {
        eprintln!(
            "warning: {} extends '{raw}', but TypeScript does not expand ${{configDir}} in extends",
            path.display()
        );
        unloaded.push(UnloadedBase {
            specifier: raw.to_string(),
            reason: UnloadedBaseReason::ConfigDirExtends,
        });
        return Ok(None);
    }
    // A package that cannot be used must not stop the load.
    let failure = match resolve_package_extends(dir, raw, sources) {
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
            "warning: {} extends npm package '{raw}', which was not found in node_modules; \
             path aliases from that package cannot be resolved{}",
            path.display(),
            pnp_archive_hint(dir)
        ),
    }
    unloaded.push(UnloadedBase {
        specifier: raw.to_string(),
        reason: if failure.is_some() {
            UnloadedBaseReason::PackageUnreadable
        } else {
            UnloadedBaseReason::PackageNotInstalled
        },
    });
    Ok(None)
}
