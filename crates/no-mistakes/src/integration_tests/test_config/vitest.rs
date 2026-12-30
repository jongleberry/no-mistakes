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
mod modules;
mod options;
mod patterns;
mod project_arrays;
pub(crate) mod setup_resolution;
mod suites;
#[cfg(test)]
pub(in crate::integration_tests) mod tests;
use merge::default_include;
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
                .map(|options| to_project(config_dir, root, options.validated(path), resolver))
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
        .map(|options| to_project(config_dir, root, options.validated(path), resolver))
        .collect())
}

/// An unread config can own unmatched tests in any folder because its root is unknown.
pub(in crate::integration_tests) fn unread_project(input: ConfigProjectInput<'_>) -> ConfigProject {
    let options = project_arrays::unread_config();
    let mut project = to_project(input.config_dir, input.root, options, input.resolver);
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
    let unproven_include = options.unproven_include();
    let any_folder = options.any_folder();
    let defaults = options.include.is_none() && unproven_include.is_empty();
    let mut include = options.include.unwrap_or_else(default_include);
    if options.proven_only || options.unread_exclude {
        include.retain(|pattern| !unproven_include.contains(pattern));
    }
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
    let mut modules = modules::dependencies(options.modules);
    resolve_setup_dependencies(
        options
            .setup_files
            .iter_mut()
            .chain(options.global_setup.iter_mut())
            .flatten()
            .chain(&mut modules),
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
    // An explicit test.exclude replaces the runner defaults, even when empty.
    let exclude = options
        .exclude
        .unwrap_or_else(|| defaults::exclude(config_dir));
    patterns::include_source(
        &mut include,
        &options.suites.in_source,
        &exclude,
        &project_root,
        resolver,
    );
    let runtime_aliases = options::combined_aliases(options.test_aliases, options.aliases);
    let additional_suites =
        options
            .suites
            .patterns(root, &project_root, defaults.then_some(&include));
    ConfigProject {
        config: None,
        run_config: options.standalone_config_path.map(|path| {
            no_mistakes_testing_engine::vitest_project_merge::RunConfig::AlsoReads(
                relative_slash_path(root, &path),
            )
        }),
        workspace: false,
        policy_name: options.name.clone(),
        runner_project_arg: options.name,
        scope: Some(relative_slash_path(root, &project_root)),
        include: patterns::prefix_globs(root, &project_root, &include),
        exclude: patterns::prefix_globs(root, &project_root, &exclude),
        jest: None,
        directory_fallback: None,
        declared_deadlines: options.deadlines,
        unproven_include: patterns::prefix_globs(root, &project_root, &unproven_include),
        any_folder,
        matcher_warnings: Vec::new(),
        module_name_mapper: mappings::for_project(&runtime_aliases, &project_root),
        runtime_aliases,
        additional_suites,
        vitest_concurrent: options.concurrent.unwrap_or(false),
        playwright_storage_state: None,
        playwright_patterns: None,
        playwright_dependencies: Vec::new(),
        playwright_name_unresolved: false,
        vitest_setup: options
            .setup_files
            .into_iter()
            .flatten()
            .chain(options.global_setup.into_iter().flatten())
            .chain(modules)
            .collect(),
    }
}
