use crate::codebase::ts_source::relative_slash_path_cow;
use crate::config::v2::schema::{StringOrList, TestProjectPolicy};
use crate::integration_tests::types::ConfigProject;
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) fn config_projects_required(
    root: &Path,
    configs: Option<&StringOrList>,
    projects: &BTreeMap<String, TestProjectPolicy>,
) -> bool {
    configs.is_none()
        || projects.is_empty()
        || configs.is_some_and(|configs| {
            configs
                .values()
                .iter()
                .any(|raw| crate::config::resolve(root, Path::new(raw)).exists())
        })
        || projects.values().any(|policy| policy.include.is_empty())
}

pub(crate) fn matching_catalog_files(
    root: &Path,
    projects: &[ConfigProject],
    names: &[String],
    files: &[PathBuf],
    unknown_name_error: &str,
) -> Result<Vec<PathBuf>> {
    let selected = projects
        .iter()
        .filter(|project| {
            names.is_empty()
                || project
                    .policy_name
                    .as_deref()
                    .is_some_and(|name| names.iter().any(|selected| selected == name))
        })
        .collect::<Vec<_>>();
    if !names.is_empty() && selected.len() != names.len() {
        anyhow::bail!("{unknown_name_error}");
    }
    let filters = selected
        .iter()
        .map(|project| crate::codebase::test_discovery::compile_project_filter(project))
        .collect::<Result<Vec<_>>>()?;
    let mut matched = files
        .iter()
        .filter(|file| {
            let relative = relative_slash_path_cow(root, file);
            filters
                .iter()
                .any(|filter| filter.is_match(relative.as_ref()))
        })
        .cloned()
        .collect::<Vec<_>>();
    matched.sort();
    matched.dedup();
    Ok(matched)
}

pub(crate) fn merge_explicit_projects(
    mut projects: Vec<ConfigProject>,
    explicit: Vec<ConfigProject>,
) -> Vec<ConfigProject> {
    for mut project in explicit {
        // Ownership overrides the test universe, not the runner's resolution base.
        for existing in projects
            .iter()
            .filter(|p| p.policy_name == project.policy_name)
        {
            project.vitest_concurrent |= existing.vitest_concurrent;
            project.runtime_aliases = existing.runtime_aliases.clone();
            project.unread_vitest_aliases = existing.unread_vitest_aliases.clone();
            project.config.clone_from(&existing.config);
        }
        projects
            .retain(|existing| existing.policy_name.as_deref() != project.policy_name.as_deref());
        projects.push(project);
    }
    projects
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
