use super::shared;
use crate::codebase::ts_resolver::ImportResolution;
use crate::integration_tests::project_config::prefix_globs;
use crate::integration_tests::types::ConfigProject;
use anyhow::Result;
use oxc_ast::ast::Program;
use std::path::Path;

mod json_projects;
mod merge;
mod options;
mod project_arrays;
pub(crate) mod setup_resolution;
#[cfg(test)]
pub(in crate::integration_tests) mod tests;

use merge::{default_include, merge_options};
pub(super) use options::{Extends, Options};
use setup_resolution::resolve_setup_dependencies;

pub(in crate::integration_tests) fn parse_program_with_resolver(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    config_dir: &Path,
    root: &Path,
    resolver: &dyn ImportResolution,
) -> Result<Vec<ConfigProject>> {
    use super::super::runner_config::record_unresolved_vitest_projects;
    let config = project_arrays::root_config(program, source, path, resolver)?;
    let config = match config {
        Some(config) if config.read => config,
        _ if is_vitest_project_array_path(path) => {
            let (options, complete) =
                project_arrays::workspace_options(program, source, path, resolver)?;
            if !complete {
                let line = project_arrays::workspace_project_line(program, source);
                record_unresolved_vitest_projects(path, line);
            }
            return Ok(options
                .into_iter()
                .flat_map(with_missed_tests)
                .map(|options| to_project(config_dir, root, options, resolver))
                .collect());
        }
        Some(config) => config,
        None => return Ok(Vec::new()),
    };
    let complete = config.gap.is_none();
    if let Some(offset) = config.gap {
        let line = project_arrays::line_for_offset(source, offset);
        record_unresolved_vitest_projects(path, line);
    }
    if !config.read {
        // No project is proven, so none may claim this config's tests.
        return Ok(Vec::new());
    }
    let mut root_options = config.options;
    let options = if config.projects.is_empty() {
        if config.explicit_projects && !complete {
            // Keep the config target without borrowing its restrictive root filters.
            root_options = Options::default();
        } else if complete {
            super::super::runner_config::record_plain_config(path, program);
        }
        vec![root_options]
    } else {
        let merged = config.projects.into_iter().map(|project| {
            if project.standalone_config {
                project
            } else {
                merge_options(&root_options, project)
            }
        });
        merged.collect()
    };
    Ok(options
        .into_iter()
        .flat_map(with_missed_tests)
        .map(|options| to_project(config_dir, root, options, resolver))
        .collect())
}

/// A config with unread patterns, and the same config for the tests they can match.
fn with_missed_tests(options: Options) -> impl Iterator<Item = Options> {
    let unfiltered = options.misses_tests().then(|| options.unfiltered());
    // Only unread spreads leave an empty list, and an empty list proves no test.
    let read = options
        .include
        .as_ref()
        .is_none_or(|include| !include.is_empty());
    read.then_some(options).into_iter().chain(unfiltered)
}

pub(crate) fn is_vitest_project_array_path(path: &Path) -> bool {
    const EXTENSIONS: &[&str] = &["mts", "ts", "mjs", "js", "cjs", "cts", "json"];
    let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
        return false;
    };
    EXTENSIONS.contains(&extension)
        && path.file_stem().is_some_and(|stem| {
            matches!(stem.to_str(), Some("vitest.workspace" | "vitest.projects"))
        })
}

pub(in crate::integration_tests) fn parse_json_with_resolver(
    source: &str,
    path: &Path,
    config_dir: &Path,
    root: &Path,
    resolver: &dyn ImportResolution,
) -> Result<Vec<ConfigProject>> {
    json_projects::parse(source, path, config_dir, root, resolver)
}

fn to_project(
    config_dir: &Path,
    root: &Path,
    mut options: Options,
    resolver: &dyn ImportResolution,
) -> ConfigProject {
    let config_dir = options.config_base.as_deref().unwrap_or(config_dir);
    let include = options.include.unwrap_or_else(default_include);
    let project_root = options
        .root
        .as_deref()
        .map(|project_root| {
            if project_root.is_absolute() {
                project_root.to_path_buf()
            } else {
                config_dir.join(project_root)
            }
        })
        .unwrap_or_else(|| config_dir.to_path_buf());
    let project_root = crate::codebase::ts_resolver::normalize_path(&project_root);
    resolve_setup_dependencies(
        options
            .setup_files
            .iter_mut()
            .chain(options.global_setup.iter_mut())
            .flatten(),
        &project_root,
        root,
        resolver,
    );
    if let Some(setups) = options.setup_files.as_mut() {
        merge::dedupe_resolved_setups(setups);
    }
    if let Some(setups) = options.global_setup.as_mut() {
        merge::dedupe_resolved_setups(setups);
    }
    ConfigProject {
        config: None,
        workspace: false,
        policy_name: options.name.clone(),
        runner_project_arg: options.name,
        scope: Some(crate::codebase::ts_source::relative_slash_path(
            root,
            &project_root,
        )),
        include: prefix_globs(root, &project_root, &include),
        exclude: prefix_globs(root, &project_root, &options.exclude.unwrap_or_default()),
        directory_fallback: None,
        declared_deadlines: options.deadlines,
        matcher_warnings: Vec::new(),
        vitest_concurrent: options.concurrent.unwrap_or(false),
        module_name_mapper: Vec::new(),
        vitest_setup: options
            .setup_files
            .into_iter()
            .flatten()
            .chain(options.global_setup.into_iter().flatten())
            .collect(),
    }
}
