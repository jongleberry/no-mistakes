use super::super::merge::{default_config, missing_config_name_error, validate_config_names};
use super::super::parse::{Cause, UnresolvedProjects};
use super::super::types::PlaywrightConfig;
use super::resolved_config_path;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub(crate) fn select_loaded(
    root: &Path,
    config_paths: &[PathBuf],
    config_name_filter: Option<&str>,
    loaded: &[(PathBuf, PlaywrightConfig)],
) -> Result<PlaywrightConfig> {
    select_loaded_with_mode(root, config_paths, config_name_filter, loaded, false)
}

/// Rule-check selection for `no-mistakes check`. Keeps #6845's uncertainty check
/// when a config name selects among multiple configs, while allowing a single
/// wrapped config to follow its factory chain to literal `projects` options.
pub(crate) fn select_loaded_for_rules(
    root: &Path,
    config_paths: &[PathBuf],
    config_name_filter: Option<&str>,
    loaded: &[(PathBuf, PlaywrightConfig)],
) -> Result<PlaywrightConfig> {
    select_loaded_with_mode(root, config_paths, config_name_filter, loaded, true)
}

fn select_loaded_with_mode(
    root: &Path,
    config_paths: &[PathBuf],
    config_name_filter: Option<&str>,
    loaded: &[(PathBuf, PlaywrightConfig)],
    allow_single_wrapped_rule: bool,
) -> Result<PlaywrightConfig> {
    if config_paths.is_empty() {
        if let Some(name) = config_name_filter {
            anyhow::bail!(
                "--project requires a named Playwright config, but no config was found matching {name}"
            );
        }
        return Ok(default_config(root));
    }

    let mut configs = config_paths
        .iter()
        .map(|path| {
            let normalized = resolved_config_path(root, path);
            let config = loaded
                .iter()
                .find(|(loaded_path, _)| *loaded_path == normalized)
                .map(|(_, config)| config.clone())
                .ok_or_else(|| {
                    anyhow::anyhow!("Playwright config was not prepared: {}", path.display())
                })?;
            Ok((normalized, config))
        })
        .collect::<Result<Vec<_>>>()?;

    let single_wrapped_rule = allow_single_wrapped_rule
        && configs.len() == 1
        && config_name_filter.is_some_and(|name| {
            let config = &configs[0].1;
            config
                .projects
                .iter()
                .any(|project| project.name.as_deref() == Some(name))
                || config
                    .projects
                    .iter()
                    .any(|project| project.uncertain_config_name.as_deref() == Some(name))
        });

    if config_name_filter.is_some() && !single_wrapped_rule {
        for (path, config) in &configs {
            if let Some(line) = config
                .projects
                .iter()
                .find_map(|project| project.uncertain_config_line)
            {
                return Err(UnresolvedProjects(path.clone(), line, Cause::Wrapper).into());
            }
        }
    }

    if single_wrapped_rule {
        if let Some(name) = config_name_filter {
            if configs[0]
                .1
                .projects
                .iter()
                .any(|project| project.uncertain_config_name.as_deref() == Some(name))
            {
                configs[0].1.name = Some(name.to_string());
            }
        }
    } else if allow_single_wrapped_rule && config_name_filter.is_none() && configs.len() > 1 {
        for (_, config) in &mut configs {
            if config.name.is_none() {
                config.name = config
                    .projects
                    .iter()
                    .find_map(|project| project.uncertain_config_name.clone());
            }
        }
    }

    // A single unnamed config has no top-level name to disambiguate, so let
    // `--project` select one of its ordinary Playwright projects directly.
    // Multiple configs must still use unique top-level names.
    let sole_unnamed_project_filter = config_name_filter.filter(|name| {
        configs.len() == 1
            && configs[0].1.name.is_none()
            && configs[0]
                .1
                .projects
                .iter()
                .any(|project| project.name.as_deref() == Some(*name))
    });
    let config_name_filter = config_name_filter.filter(|_| sole_unnamed_project_filter.is_none());
    validate_config_names(&configs, config_name_filter)?;
    match config_name_filter {
        Some(name)
            if !configs
                .iter()
                .any(|(_, config)| config.name.as_deref() == Some(name)) =>
        {
            return Err(missing_config_name_error(name));
        }
        _ => {}
    }

    let mut projects = Vec::new();
    for (_, config) in configs {
        if config_name_filter.is_some_and(|name| config.name.as_deref() != Some(name)) {
            continue;
        }
        projects.extend(config.projects.into_iter().filter(|project| {
            sole_unnamed_project_filter.is_none_or(|name| project.name.as_deref() == Some(name))
        }));
    }

    Ok(PlaywrightConfig {
        name: config_name_filter.map(str::to_string),
        projects,
    })
}
