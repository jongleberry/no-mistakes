use super::schema::NoMistakesConfig;
use crate::{find_automatic_config_path_from_visible, find_automatic_config_path_with, resolve};
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};
const V2_STEMS: &[&str] = &[".no-mistakes"];
#[doc(hidden)]
pub fn automatic_v2_config_paths(root: &Path) -> Vec<PathBuf> {
    V2_STEMS
        .iter()
        .flat_map(|stem| {
            crate::CONFIG_EXTENSIONS
                .iter()
                .map(move |ext| RepoPath::resolve_os_path(root, &format!("{stem}.{ext}")))
        })
        .collect()
}
mod aliases;
mod declared;
mod fragment_validation;
mod fragments;
mod generated_sources;
mod merge_values;
mod named_entries;
mod named_locations;
mod rule_options;
mod strict_value;
pub use declared::declared_config_from_visible;
mod sections;
mod selection;
mod workspace;
pub use selection::{load_selection, select_config_from_visible};
#[doc(hidden)]
pub use workspace::{go_work_file, go_work_modules, GoWorkFile};
mod provenance;
pub use fragments::ConfigSelection;
#[doc(hidden)]
pub use fragments::{classify_fragment, parse_sources_quiet, ConfigDocument};
mod check_commands;
mod deprecations;
mod external_config;
mod json_relation_map_keys;
#[doc(hidden)]
pub mod legacy_guardrails;
use deprecations::emit_v2_deprecation_warnings;
mod path_globs;
mod project_roots;
mod rule_keys;
mod validation;
use validation::validate_v2_config;
mod swift_commands;
mod targeted_triggers;
mod test_config;
#[doc(hidden)]
pub use test_config::compile_runner_glob;
pub fn load_v2_config_with(
    root: &Path,
    cli_config: Option<&Path>,
    discover_visible: impl FnOnce(&Path) -> Vec<PathBuf>,
) -> Result<NoMistakesConfig> {
    load_v2_config_with_path_using(root, cli_config, discover_visible).map(|(config, _)| config)
}

pub fn load_v2_config_with_path_using(
    root: &Path,
    cli_config: Option<&Path>,
    discover_visible: impl FnOnce(&Path) -> Vec<PathBuf>,
) -> Result<(NoMistakesConfig, Option<PathBuf>)> {
    if cli_config.is_some() || !RepoPath::resolve_os_path(root, ".no-mistakes").is_dir() {
        if cli_config.is_some() {
            return load_v2_config_with_path_from_visible(root, cli_config, &[]);
        }
        if let Some((path, source)) = find_by_stems_with(root, V2_STEMS, discover_visible)? {
            return Ok((parse_v2_config(root, &source, &path)?, Some(path)));
        }
        legacy_guardrails::reject_automatic(root)?;
        return Ok((NoMistakesConfig::default(), None));
    }
    let visible = discover_visible(root);
    load_v2_config_with_path_from_visible(root, None, &visible)
}
/// Load config while reusing a request's canonical visible-path candidates.
/// Explicit configs deliberately bypass visibility filtering, matching
/// [`load_v2_config`].
#[doc(hidden)]
pub fn load_v2_config_from_visible(
    root: &Path,
    cli_config: Option<&Path>,
    visible_paths: &[PathBuf],
) -> Result<NoMistakesConfig> {
    load_v2_config_with_path_from_visible(root, cli_config, visible_paths).map(|(config, _)| config)
}
#[doc(hidden)]
pub fn load_v2_config_with_path_from_visible(
    root: &Path,
    cli_config: Option<&Path>,
    visible_paths: &[PathBuf],
) -> Result<(NoMistakesConfig, Option<PathBuf>)> {
    if let Some(path) = cli_config {
        let resolved = resolve(root, path);
        if !resolved.exists() {
            anyhow::bail!("config file does not exist: {}", resolved.display());
        }
        legacy_guardrails::reject_explicit(&resolved)?;
        let source = std::fs::read_to_string(&resolved)?;
        return Ok((parse_v2_config(root, &source, &resolved)?, Some(resolved)));
    }

    let selection = select_config_from_visible(root, None, visible_paths)?;
    let config =
        selection::load_selection(root, &selection, |path| Ok(std::fs::read_to_string(path)?))?;
    Ok((config, selection.primary))
}

#[doc(hidden)]
pub fn effective_v2_config_path_from_visible(
    root: &Path,
    cli_config: Option<&Path>,
    visible_paths: &[PathBuf],
) -> Result<Option<PathBuf>> {
    Ok(if let Some(path) = cli_config {
        let resolved = resolve(root, path);
        if !resolved.exists() {
            anyhow::bail!("config file does not exist: {}", resolved.display());
        }
        legacy_guardrails::reject_explicit(&resolved)?;
        Some(resolved)
    } else {
        let path = find_automatic_config_path_from_visible(root, V2_STEMS, visible_paths)?;
        if path.is_none() {
            legacy_guardrails::reject_automatic_when_no_modern_config(root, visible_paths)?;
        }
        path
    })
}

fn parse_v2_config(root: &Path, source: &str, path: &Path) -> Result<NoMistakesConfig> {
    let mut config = parse_v2_config_quiet(root, source, path)?;
    selection::validate_checkout(root, &mut config, &[ConfigDocument::primary(path, source)])?;
    workspace::expand(root, &mut config.tests.go, |p| {
        Ok(std::fs::read_to_string(p)?)
    })?;
    emit_v2_deprecation_warnings(&config, path);
    Ok(config)
}

/// Parse and validate v2 config without emitting compatibility warnings.
/// Historical config comparisons use this so one request does not print a
/// warning for a revision that is not its active configuration.
#[doc(hidden)]
pub fn parse_v2_config_quiet(root: &Path, source: &str, path: &Path) -> Result<NoMistakesConfig> {
    parse_sources_quiet(root, &[ConfigDocument::primary(path, source)])
}
fn finish_config<'a>(
    root: &Path,
    config: &mut NoMistakesConfig,
    path: &Path,
    documents: impl IntoIterator<Item = (&'a Path, &'a str)>,
) -> Result<()> {
    super::postgres_project_scope::materialize(config)?;
    rule_options::validate(root, config, path, documents)?;
    config.materialize_analysis_defaults()?;
    for policy in config.tests.vitest.projects.values_mut() {
        if !policy.setup_files.is_empty() {
            policy.declaration_path = Some(no_mistakes_rule_kernel::paths::normalize_path(path));
        }
    }
    config.loaded_config_path =
        super::schema::loaded_path::LoadedConfigPath(Some(path.to_path_buf()));
    Ok(())
}

/// Return the directory that contains the effective config for `root`.
pub fn find_config_root(root: &Path) -> PathBuf {
    root.to_path_buf()
}

fn find_by_stems_with(
    root: &Path,
    stems: &[&str],
    discover_visible: impl FnOnce(&Path) -> Vec<PathBuf>,
) -> Result<Option<(PathBuf, String)>> {
    let Some(path) = find_automatic_config_path_with(root, stems, discover_visible)? else {
        return Ok(None);
    };
    let source = std::fs::read_to_string(&path)?;
    Ok(Some((path, source)))
}

#[cfg(test)]
mod fragment_selection_tests;
#[cfg(test)]
mod fragment_tests;
#[cfg(test)]
mod project_roots_tests;
#[cfg(test)]
mod tests;

#[doc(hidden)]
pub use fragments::DEFAULT_BASELINE_FILE;
