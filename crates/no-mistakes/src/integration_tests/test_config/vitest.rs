use super::shared;
use crate::codebase::ts_resolver::ImportResolution;
use crate::codebase::ts_source::relative_slash_path;
use crate::integration_tests::project_config::ConfigProjectInput;
use crate::integration_tests::types::ConfigProject;
use anyhow::Result;
use oxc_ast::ast::Program;
use std::path::Path;
#[cfg(test)]
mod conditional_spread_tests;
pub(crate) mod defaults;
mod json_projects;
mod mappings;
mod merge;
mod merge_setups;
mod modules;
mod options;
mod patterns;
mod project_arrays;
#[doc(hidden)]
pub mod setup_resolution;
mod storybook;
mod suites;
#[cfg(test)]
pub(in crate::integration_tests) mod tests;
pub(crate) use merge::default_include;
pub(super) use options::{Extends, ListSource, Options};
use setup_resolution::resolve_setup_dependencies;

pub(in crate::integration_tests) fn parse_program_with_resolver(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    config_dir: &Path,
    root: &Path,
    resolver: &dyn ImportResolution,
    mapped: Option<&Path>,
) -> Result<Vec<ConfigProject>> {
    use super::super::runner_config::record_unresolved_vitest_projects;
    let config = project_arrays::root_config(program, source, path, mapped, resolver)?;
    let config = match config {
        Some(config) if config.read => config,
        _ if is_vitest_project_array_path(path) => {
            let (options, complete) =
                project_arrays::workspace_options(program, source, path, mapped, resolver)?;
            if !complete {
                let line = project_arrays::workspace_project_line(program, source);
                record_unresolved_vitest_projects(path, line);
            }
            return Ok(options
                .into_iter()
                .map(|options| {
                    to_project(
                        path,
                        config_dir,
                        root,
                        mapped,
                        options.validated(path),
                        resolver,
                    )
                })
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
            root_options = project_arrays::unread_config();
        } else if complete {
            super::super::runner_config::record_plain_config(path, program);
        }
        vec![root_options]
    } else {
        let modern = defaults::modern_projects(config_dir);
        merge::projects(&root_options, config.projects, modern)
    };
    Ok(options
        .into_iter()
        .map(|options| {
            to_project(
                path,
                config_dir,
                root,
                mapped,
                options.validated(path),
                resolver,
            )
        })
        .collect())
}

/// An unread config can own unmatched tests in any folder because its root is unknown.
pub(in crate::integration_tests) fn unread_project(input: ConfigProjectInput<'_>) -> ConfigProject {
    let options = project_arrays::unread_config();
    let mut project = to_project(
        input.path,
        input.config_dir,
        input.root,
        None,
        options,
        input.resolver,
    );
    project.config = Some(input.raw.to_string());
    project.workspace = is_vitest_project_array_path(input.path);
    project
}

pub(crate) use patterns::is_vitest_project_array_path;
pub(crate) use project_arrays::is_vitest_project_config;

pub(in crate::integration_tests) fn parse_json_with_resolver(
    source: &str,
    path: &Path,
    config_dir: &Path,
    root: &Path,
    resolver: &dyn ImportResolution,
    mapped: Option<&Path>,
) -> Result<Vec<ConfigProject>> {
    json_projects::parse(source, path, config_dir, root, mapped, resolver)
}

fn cwd_root_for_aliases(
    runner_config: &Path,
    config_dir: &Path,
    root: &Path,
    mapped: Option<&Path>,
    standalone_config: bool,
) -> Option<std::path::PathBuf> {
    use crate::codebase::ts_resolver::normalize_path;
    let norm_root = normalize_path(root);
    if let Some(dir) = mapped {
        return (normalize_path(dir) == norm_root).then_some(norm_root);
    }
    if !standalone_config
        && normalize_path(config_dir) == norm_root
        && runner_config
            .parent()
            .map(normalize_path)
            .as_deref()
            == Some(norm_root.as_path())
    {
        return Some(norm_root);
    }
    None
}

include!("vitest/materialize.rs");
