use super::resolved::{resolve_loaded_config, ResolvedConfig};
use super::v2::discover::{
    declared_config_from_visible, load_selection, load_v2_config_with,
    load_v2_config_with_path_using, select_config_from_visible, ConfigSelection,
};
use super::v2::schema::NoMistakesConfig;
use super::{find_automatic_config_path_with, load_config_with};
use crate::codebase::ts_source::{
    discover_visible_paths, FileInventory, SourceStore, VisiblePathSnapshot,
};
use anyhow::Result;
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub fn load_config<T: DeserializeOwned + Default>(
    root: &Path,
    cli_config: Option<&Path>,
    stems: &[&str],
) -> Result<T> {
    load_config_with(root, cli_config, stems, discover_visible_paths)
}

pub fn find_automatic_config_path(root: &Path, stems: &[&str]) -> Result<Option<PathBuf>> {
    find_automatic_config_path_with(root, stems, discover_visible_paths)
}

/// Load the unified `.no-mistakes.yml` (or a recognized legacy config) from
/// `root`, returning a [`NoMistakesConfig`].
///
/// Discovery order:
/// 1. `cli_config` if provided.
/// 2. `.no-mistakes.{yaml,yml,json,jsonc}` in `root`.
/// 3. Empty default.
pub fn load_v2_config(root: &Path, cli_config: Option<&Path>) -> Result<NoMistakesConfig> {
    load_v2_config_with(root, cli_config, discover_visible_paths)
}

#[doc(hidden)]
pub fn load_v2_config_with_path(
    root: &Path,
    cli_config: Option<&Path>,
) -> Result<(NoMistakesConfig, Option<PathBuf>)> {
    load_v2_config_with_path_using(root, cli_config, discover_visible_paths)
}

pub(crate) fn load_v2_config_from_selected_source_store(
    root: &Path,
    selection: &ConfigSelection,
    sources: &SourceStore,
) -> Result<NoMistakesConfig> {
    let config = load_selection(root, selection, |path| {
        sources
            .read_path(path)
            .map(|source| source.to_string())
            .map_err(|error| anyhow::anyhow!("reading {}: {}", path.display(), error))
    })?;
    sources.configure_auto_imports(root, &config)?;
    Ok(config)
}

#[doc(hidden)]
pub fn load_v2_config_from_source_store(
    root: &Path,
    cli_config: Option<&Path>,
    visible_paths: &[PathBuf],
    sources: &SourceStore,
) -> Result<NoMistakesConfig> {
    let selection = select_config_from_visible(root, cli_config, visible_paths)?;
    let config = load_v2_config_from_selected_source_store(root, &selection, sources)?;
    sources.configure_reads(root, &config.filesystem)?;
    Ok(config)
}

/// Load and validate the authored configuration, returning its merged declared values.
pub fn declared_config(root: &Path, cli_config: Option<&Path>) -> Result<serde_json::Value> {
    let visible = if cli_config.is_none() {
        discover_visible_paths(root)
    } else {
        Vec::new()
    };
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&visible)));
    declared_config_from_visible(root, cli_config, &visible, |path| {
        sources
            .read_path(path)
            .map(|source| source.to_string())
            .map_err(|error| anyhow::anyhow!("reading {}: {error}", path.display()))
    })
}

pub fn resolve_config(root: &Path, config: Option<&Path>) -> Result<ResolvedConfig> {
    let snapshot = VisiblePathSnapshot::new(root);
    let visible = snapshot.paths_for(root);
    let sources = snapshot.source_store_for(root);
    let config = load_v2_config_from_source_store(root, config, &visible, &sources)?;
    resolve_loaded_config(root, &config, &visible)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
