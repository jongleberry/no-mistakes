use super::parse::parse_from_path_with_sources;
use super::types::PlaywrightConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::paths::resolve;
use no_mistakes_ts_analysis::source_access::{read_prepared_or_open, SourceAccess};
use no_mistakes_ts_facts::path_norm::normalize_path;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod select;
pub use select::{select_loaded, select_loaded_for_rules};

pub fn load(root: &Path, config_path: &Path) -> Result<PlaywrightConfig> {
    load_with_sources(root, config_path, None)
}

pub fn load_with_sources(
    root: &Path,
    config_path: &Path,
    sources: Option<&dyn SourceAccess>,
) -> Result<PlaywrightConfig> {
    // Resolve bare config paths (e.g. "playwright.config.ts") against `root`.
    let resolved;
    let config_path = match config_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => config_path,
        _ => {
            resolved = resolve(root, config_path);
            &resolved
        }
    };

    if !config_path.exists() {
        anyhow::bail!(
            "Playwright config does not exist: {}",
            config_path.display()
        );
    }

    let source =
        read_prepared_or_open(sources, config_path).map_err(|error| anyhow::anyhow!("{error}"))?;
    let parent = config_path.parent().unwrap_or(root);
    parse_from_path_with_sources(&source, config_path, parent, sources)
}

pub fn load_many(
    root: &Path,
    config_paths: &[PathBuf],
    config_name_filter: Option<&str>,
) -> Result<PlaywrightConfig> {
    load_many_with_sources(root, config_paths, config_name_filter, None)
}

pub fn load_many_with_sources(
    root: &Path,
    config_paths: &[PathBuf],
    config_name_filter: Option<&str>,
    sources: Option<&dyn SourceAccess>,
) -> Result<PlaywrightConfig> {
    if config_name_filter.is_some() && config_paths.len() > 1 {
        return super::selection::load_with_resolver(
            root,
            config_paths,
            config_name_filter,
            sources,
            None,
            None,
        );
    }
    let configs = load_configs_with_sources(root, config_paths, sources)?;
    select_loaded(root, config_paths, config_name_filter, &configs)
}

pub fn load_configs_with_sources(
    root: &Path,
    config_paths: &[PathBuf],
    sources: Option<&dyn SourceAccess>,
) -> Result<Vec<(PathBuf, PlaywrightConfig)>> {
    if config_paths.is_empty() {
        return Ok(Vec::new());
    }

    if crate::ast::request_parse_cache_active() {
        // The cached OXC programs are intentionally same-thread. Aggregate analysis
        // loads configs on the owning thread so later runner/check consumers can reuse
        // them; standalone config loading remains parallel.
        config_paths
            .iter()
            .map(|path| load_with_path(root, path, sources))
            .collect()
    } else {
        config_paths
            .par_iter()
            .map(|path| load_with_path(root, path, sources))
            .collect()
    }
}

fn load_with_path(
    root: &Path,
    config_path: &Path,
    sources: Option<&dyn SourceAccess>,
) -> Result<(PathBuf, PlaywrightConfig)> {
    let config = match sources {
        None => load(root, config_path)?,
        Some(_) => load_with_sources(root, config_path, sources)?,
    };
    Ok((resolved_config_path(root, config_path), config))
}

pub fn resolved_config_path(root: &Path, config_path: &Path) -> PathBuf {
    normalize_path(&resolve(root, config_path))
}

#[doc(hidden)]
pub fn load_partial_with_sources(
    root: &Path,
    path: &Path,
    sources: &dyn SourceAccess,
) -> Result<(PlaywrightConfig, super::parse::ProjectFailures)> {
    let path = resolved_config_path(root, path);
    let source =
        read_prepared_or_open(Some(sources), &path).map_err(|error| anyhow::anyhow!("{error}"))?;
    super::parse::parse_partial(&source, &path, path.parent().unwrap_or(root), Some(sources))
}
