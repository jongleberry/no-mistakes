use anyhow::{Context, Result};
use jsonc_parser::ParseOptions;
use no_mistakes_invocation::RepoPath;
use serde::de::DeserializeOwned;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const CONFIG_EXTENSIONS: &[&str] = &["yaml", "yml", "json", "jsonc"];

pub fn load_config_with<T: DeserializeOwned + Default>(
    root: &Path,
    cli_config: Option<&Path>,
    stems: &[&str],
    discover_visible: impl FnOnce(&Path) -> Vec<PathBuf>,
) -> Result<T> {
    let Some(path) = find_config_path_with(root, cli_config, stems, discover_visible)? else {
        return Ok(T::default());
    };

    let source = std::fs::read_to_string(&path)?;
    parse_config(&source, &path)
}

/// Load a legacy config while reusing the caller's request-scoped visible
/// paths for automatic discovery. An explicit CLI path remains authoritative,
/// including when Git ignores that path.
pub fn load_config_from_visible<T: DeserializeOwned + Default>(
    root: &Path,
    cli_config: Option<&Path>,
    stems: &[&str],
    visible_paths: &[PathBuf],
) -> Result<T> {
    let path = if let Some(path) = cli_config {
        let config_path = resolve(root, path);
        if !config_path.exists() {
            anyhow::bail!("config file does not exist: {}", config_path.display());
        }
        Some(config_path)
    } else {
        find_automatic_config_path_from_visible(root, stems, visible_paths)?
    };
    let Some(path) = path else {
        return Ok(T::default());
    };

    let source = std::fs::read_to_string(&path)?;
    parse_config(&source, &path)
}

fn find_config_path_with(
    root: &Path,
    cli_config: Option<&Path>,
    stems: &[&str],
    discover_visible: impl FnOnce(&Path) -> Vec<PathBuf>,
) -> Result<Option<PathBuf>> {
    if let Some(path) = cli_config {
        let config_path = resolve(root, path);
        if !config_path.exists() {
            anyhow::bail!("config file does not exist: {}", config_path.display());
        }
        return Ok(Some(config_path));
    }

    find_automatic_config_path_with(root, stems, discover_visible)
}

pub fn find_automatic_config_path_with(
    root: &Path,
    stems: &[&str],
    discover_visible: impl FnOnce(&Path) -> Vec<PathBuf>,
) -> Result<Option<PathBuf>> {
    if !stems.iter().any(|stem| {
        CONFIG_EXTENSIONS.iter().any(|extension| {
            RepoPath::resolve_os_path(root, &format!("{stem}.{extension}")).exists()
        })
    }) {
        return Ok(None);
    }
    let visible_paths = discover_visible(root);
    find_automatic_config_path_from_visible(root, stems, &visible_paths)
}

pub fn find_automatic_config_path_from_visible(
    root: &Path,
    stems: &[&str],
    visible_paths: &[PathBuf],
) -> Result<Option<PathBuf>> {
    let visible_paths: HashSet<PathBuf> = visible_paths
        .iter()
        .map(|path| no_mistakes_rule_kernel::paths::normalize_path(path))
        .collect();
    for stem in stems {
        let mut found_configs = Vec::new();
        for extension in CONFIG_EXTENSIONS {
            let path = RepoPath::resolve_os_path(root, &format!("{stem}.{extension}"));
            if path.exists()
                && visible_paths.contains(&no_mistakes_rule_kernel::paths::normalize_path(&path))
            {
                found_configs.push(path);
            }
        }
        match found_configs.len() {
            0 => {}
            1 => return Ok(found_configs.pop()),
            _ => return multiple_configs_error(&found_configs),
        }
    }
    Ok(None)
}

fn multiple_configs_error<T>(found_configs: &[PathBuf]) -> Result<T> {
    let files = found_configs
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    anyhow::bail!("multiple config files found under --root: {files}");
}

pub fn parse_config<T: DeserializeOwned>(source: &str, path: &Path) -> Result<T> {
    let extension = path.extension().and_then(|e| e.to_str());
    match extension {
        Some("yaml" | "yml") => serde_yaml::from_str(source)
            .with_context(|| format!("failed to parse {}", path.display())),
        Some("json") => serde_json::from_str(source)
            .with_context(|| format!("failed to parse {}", path.display())),
        Some("jsonc") => {
            duplicate_keys::reject(source, path)?;
            serde_json::from_value(jsonc_parser::parse_to_serde_value(
                source,
                &jsonc_parse_options(),
            )?)
            .with_context(|| format!("failed to parse {}", path.display()))
        }
        Some(extension) => anyhow::bail!(
            "unsupported config file extension .{extension}; supported extensions are .yaml, .yml, .json, and .jsonc"
        ),
        None => anyhow::bail!(
            "unsupported config file without extension; supported extensions are .yaml, .yml, .json, and .jsonc"
        ),
    }
}

pub fn jsonc_parse_options() -> ParseOptions {
    ParseOptions {
        allow_comments: true,
        allow_loose_object_property_names: false,
        allow_trailing_commas: true,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_extended_string_escapes: false,
        allow_non_finite_numbers: false,
    }
}

pub use no_mistakes_rule_kernel::paths::resolve;

mod core_loaders;
pub use core_loaders::{find_automatic_config_path, load_config};
mod duplicate_keys;
#[path = "config/resolve.rs"]
pub mod resolved;
pub mod source_locations;
pub mod v2;
pub use resolved::resolve_config;

#[cfg(test)]
mod tests;

/// A sibling repository can be analyzed only from a shared root. Check both
/// lexical parents and existing symlinks, including parents of missing files.
pub(crate) fn require_in_root(root: &Path, path: &Path, setting: &str) -> Result<()> {
    use no_mistakes_rule_kernel::paths::normalize_path;
    let root = normalize_path(root);
    let target = normalize_path(&resolve(&root, path));
    let canonical = root.canonicalize().unwrap_or_else(|_| root.clone());
    let outside = !target.starts_with(&root)
        || target
            .ancestors()
            .find_map(|dir| dir.canonicalize().ok())
            .is_some_and(|dir| !dir.starts_with(&canonical));
    if outside {
        anyhow::bail!(
            "{setting} `{}` is outside --root `{}`. Run from a common parent and list each repository relative to it.",
            path.display(),
            root.display()
        );
    }
    Ok(())
}
