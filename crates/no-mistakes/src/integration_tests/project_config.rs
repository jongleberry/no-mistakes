use super::test_config;
use super::types::{ConfigProject, Framework};
use crate::codebase::testing_analysis::integration::PlaywrightSelection;
use crate::codebase::ts_resolver::{ImportResolution, TsConfig};
use crate::config::v2::schema::StringOrList;
use anyhow::{Context, Result};
use std::path::Path;
mod bun;
mod discovery;
mod globs;
mod json;
mod parse;
mod policy_setups;
mod unread;
pub(crate) use discovery::discovered_config_paths;
#[doc(hidden)]
pub use discovery::{config_values_from_visible, resolve_config_path};
#[doc(hidden)]
pub use globs::build_globset;
pub(in crate::integration_tests) use globs::expand_explicit_config_values;
pub(crate) use globs::{is_glob as is_config_glob, prefix_globs};
pub(super) use json::{load_jest_json_projects, load_vitest_json_projects};
pub(in crate::integration_tests) use parse::load_config_projects_from_program;
pub(crate) use policy_setups::dependencies as policy_setup_dependencies;

#[doc(hidden)]
pub fn load_projects(
    root: &Path,
    framework: Framework,
    configs: Option<&StringOrList>,
) -> Result<Vec<ConfigProject>> {
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(root);
    let visible_paths = snapshot.paths_for(root);
    let tsconfig =
        crate::codebase::ts_resolver::resolve_tsconfig_from_visible(None, root, &visible_paths)?;
    load_projects_from_visible(root, framework, configs, &visible_paths, &tsconfig)
}

pub(crate) fn load_projects_from_visible(
    root: &Path,
    framework: Framework,
    configs: Option<&StringOrList>,
    visible_paths: &[std::path::PathBuf],
    tsconfig: &TsConfig,
) -> Result<Vec<ConfigProject>> {
    let catalog =
        crate::codebase::ts_resolver::TsConfigCatalog::forced(root, tsconfig.clone(), None);
    load_projects_from_visible_with_catalog(root, framework, configs, visible_paths, &catalog)
}

pub fn load_projects_from_visible_with_catalog(
    root: &Path,
    framework: Framework,
    configs: Option<&StringOrList>,
    visible_paths: &[std::path::PathBuf],
    tsconfig_catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
) -> Result<Vec<ConfigProject>> {
    load_with_directory_policy(
        root,
        framework,
        configs,
        visible_paths,
        tsconfig_catalog,
        DirectoryPolicy::Strict,
    )
}

#[derive(Clone, Copy)]
pub(crate) enum DirectoryPolicy<'a> {
    Strict,
    KnownOnly(&'a std::cell::OnceCell<String>),
    /// Only actual runner selections prove ownership. Flag opaque project lists.
    Ownership(&'a std::cell::RefCell<PlaywrightSelection>),
}

pub(crate) fn load_with_directory_policy(
    root: &Path,
    framework: Framework,
    configs: Option<&StringOrList>,
    visible_paths: &[std::path::PathBuf],
    tsconfig_catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
    policy: DirectoryPolicy<'_>,
) -> Result<Vec<ConfigProject>> {
    // Keep every path used for config-relative glob prefixing in the same
    // lexical form. Callers may pass roots containing `..`, while the frozen
    // visible inventory is canonicalized during discovery.
    let normalized_root = crate::codebase::ts_resolver::normalize_path(root);
    let root = normalized_root.as_path();
    let mut visible_files = visible_paths
        .iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .collect::<crate::fx::PathSet>();
    let config_values = if let Some(configs) = configs {
        let config_values =
            globs::expand_explicit_config_values(root, &configs.values(), &visible_files);
        visible_files.extend(
            config_values
                .iter()
                .map(|raw| resolve_config_path(root, raw)),
        );
        config_values
    } else {
        discovery::discovered_configs(root, framework, &visible_files)
    };
    // The resolver canonicalizes every visible path.
    if config_values.is_empty() {
        return Ok(Vec::new());
    }
    let mut listed = unread::ListedProjects::default();
    let resolver =
        crate::integration_tests::runner_config::scoped_resolver(tsconfig_catalog, &visible_files);
    // A closed list in one file cannot rule out policies in another config.
    let single_config = configs.is_some() && config_values.len() == 1;
    for raw in &config_values {
        let path = resolve_config_path(root, raw);
        if !visible_files.contains(&path) {
            anyhow::bail!(
                "{} config does not exist: {}",
                framework.as_str(),
                path.display()
            );
        }
        let source = crate::integration_tests::runner_config::read_request_source(&path)
            .with_context(|| {
                format!(
                    "{} config does not exist: {}",
                    framework.as_str(),
                    path.display()
                )
            })?;
        let config_dir = path.parent().unwrap_or(root);
        listed.load(
            ConfigProjectInput {
                root,
                framework,
                raw,
                path: &path,
                source: &source,
                config_dir,
                resolver: &resolver,
            },
            &visible_files,
            policy,
        )?;
    }
    let mut projects = listed.finish();
    if framework == Framework::Jest {
        for raw in &config_values {
            let path = resolve_config_path(root, raw);
            crate::integration_tests::runner_config::forget_ignored_jest_projects(&path);
        }
    }
    if !single_config {
        for directory in projects
            .iter_mut()
            .filter_map(|p| p.directory_fallback.as_mut())
        {
            directory.names_complete = false;
        }
    }
    Ok(projects)
}

pub(super) use bun::ConfigProjectInput;
pub(super) fn load_config_projects_inner(
    input: ConfigProjectInput<'_>,
    visible_files: Option<&crate::fx::PathSet>,
    policy: DirectoryPolicy<'_>,
) -> Result<Vec<ConfigProject>> {
    let ConfigProjectInput {
        framework,
        path,
        source,
        ..
    } = input;
    if !framework.has_js_runner_config() {
        return Ok(Vec::new());
    }
    if framework == Framework::Bun {
        return bun::projects(input);
    }
    if framework == Framework::Jest {
        return test_config::jest::parse_config_input(&input, visible_files);
    }
    if framework == Framework::Vitest
        && path.extension().and_then(|value| value.to_str()) == Some("json")
    {
        anyhow::ensure!(
            test_config::vitest::is_vitest_project_array_path(path),
            "unsupported Vitest JSON config filename: {}; use vitest.workspace.json or vitest.projects.json",
            path.display()
        );
        return json::load_vitest_json_projects(input);
    }
    crate::integration_tests::runner_config::with_program(path, source, |program, _| {
        load_config_projects_from_program(input, program, visible_files, policy)
    })?
}
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
