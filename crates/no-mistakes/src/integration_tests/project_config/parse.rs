use super::test_config;
use super::ConfigProjectInput;
use crate::integration_tests::types::{ConfigProject, Framework};
use anyhow::Result;
use oxc_ast::ast::Program;

pub(in crate::integration_tests) fn load_config_projects_from_program(
    input: ConfigProjectInput<'_>,
    program: &Program<'_>,
    visible_files: Option<&crate::fx::PathSet>,
    policy: super::DirectoryPolicy<'_>,
    mapped: Option<&std::path::Path>,
) -> Result<Vec<ConfigProject>> {
    let ConfigProjectInput {
        root,
        framework,
        raw,
        path,
        source,
        config_dir,
        resolver,
    } = input;
    match framework {
        Framework::Playwright => {
            let parsed = test_config::playwright::parse_program_with_resolver(
                program, source, path, config_dir, resolver, policy,
            );
            let mut parsed = parsed?;
            crate::integration_tests::runner_config::record_playwright_config_projects(
                path,
                crate::codebase::ts_source::relative_slash_path(root, path),
                parsed.declared_names_complete,
                parsed.declared_project_names.clone(),
            );
            crate::integration_tests::resolve_setup_dependencies(
                parsed.setups.iter_mut(),
                config_dir,
                root,
                resolver,
            );
            parsed.into_projects_from_visible(root, raw, visible_files)
        }
        Framework::Vitest => {
            let workspace = test_config::vitest::is_vitest_project_array_path(path);
            let parsed = test_config::vitest::parse_program_with_resolver(
                program, source, path, config_dir, root, resolver, mapped,
            );
            let parsed = parsed?;
            Ok(parsed
                .into_iter()
                .map(|mut project| {
                    project.config = Some(raw.to_string());
                    project.workspace = workspace;
                    project
                })
                .collect())
        }
        Framework::Jest => test_config::jest::parse_program_input(&input, program, visible_files),
        _ => Ok(Vec::new()),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
