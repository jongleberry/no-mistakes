use super::parse::{parse_from_path_with_sources, parse_partial};
use super::types::PlaywrightConfig;
use crate::codebase::ts_source::SourceStore;
use anyhow::Result;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod select;
pub(crate) use select::{select_loaded, select_loaded_for_rules};

pub fn load(root: &Path, config_path: &Path) -> Result<PlaywrightConfig> {
    load_with_sources(root, config_path, None)
}

pub(crate) fn load_with_sources(
    root: &Path,
    config_path: &Path,
    sources: Option<&SourceStore>,
) -> Result<PlaywrightConfig> {
    // Resolve a bare config path (one with no parent directory component, like
    // "playwright.config.ts") against `root` so that filesystem operations use
    // an absolute path independent of the process working directory.
    let resolved;
    let config_path = match config_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => config_path,
        _ => {
            resolved = crate::config::resolve(root, config_path);
            &resolved
        }
    };

    if !config_path.exists() {
        anyhow::bail!(
            "Playwright config does not exist: {}",
            config_path.display()
        );
    }

    let source = SourceStore::read_prepared_or_open(sources, config_path)
        .map_err(|error| anyhow::anyhow!("{error}"))?;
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

pub(crate) fn load_many_with_sources(
    root: &Path,
    config_paths: &[PathBuf],
    config_name_filter: Option<&str>,
    sources: Option<&SourceStore>,
) -> Result<PlaywrightConfig> {
    if config_name_filter.is_some() && config_paths.len() > 1 {
        return super::selection::load(root, config_paths, config_name_filter, sources, None);
    }
    let configs = load_configs_with_sources(root, config_paths, sources)?;
    select_loaded(root, config_paths, config_name_filter, &configs)
}

pub(crate) fn load_configs_with_sources(
    root: &Path,
    config_paths: &[PathBuf],
    sources: Option<&SourceStore>,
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
    sources: Option<&SourceStore>,
) -> Result<(PathBuf, PlaywrightConfig)> {
    let config = match sources {
        None => load(root, config_path)?,
        Some(_) => load_with_sources(root, config_path, sources)?,
    };
    Ok((resolved_config_path(root, config_path), config))
}

pub(super) fn resolved_config_path(root: &Path, config_path: &Path) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(root, config_path))
}

#[doc(hidden)]
pub fn load_partial_with_sources(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
) -> Result<(PlaywrightConfig, super::parse::ProjectFailures)> {
    let path = resolved_config_path(root, path);
    let source = SourceStore::read_prepared_or_open(Some(sources), &path)
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    parse_partial(&source, &path, path.parent().unwrap_or(root), Some(sources))
}
