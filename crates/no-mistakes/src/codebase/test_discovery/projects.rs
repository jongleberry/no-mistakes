use crate::config::v2::schema::{NoMistakesConfig, StringOrList, TestProjectPolicy};
use crate::integration_tests::types::ConfigProject;
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::types::TestRunner;

mod policies;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "projects/swift_package_policy_tests.rs"]
mod swift_package_policy_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "projects/swift_prefix_plan_tests.rs"]
mod swift_prefix_plan_tests;
#[cfg(test)]
mod tests;

use policies::apply_explicit_policy_projects;
pub(super) use policies::explicit_policy_projects;

pub(super) fn runner_projects_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
    visible_paths: &[PathBuf],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
) -> Result<Vec<ConfigProject>> {
    let catalog =
        crate::codebase::ts_resolver::TsConfigCatalog::forced(root, tsconfig.clone(), None);
    runner_projects_from_visible_with_catalog(root, config, runner, visible_paths, &catalog)
}

#[doc(hidden)]
pub fn runner_projects_from_visible_with_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
    visible_paths: &[PathBuf],
    tsconfig_catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
) -> Result<Vec<ConfigProject>> {
    if runner == TestRunner::Dotnet {
        return Ok(super::dotnet_projects::dotnet_projects_from_visible(
            root,
            config,
            visible_paths,
        ));
    }
    if runner == TestRunner::Swift {
        return Ok(super::swift_projects::swift_projects_from_visible(
            root,
            config,
            visible_paths,
        ));
    }
    if runner.is_language_frontend() {
        return Ok(super::lang_projects::language_projects(
            root, config, runner,
        ));
    }
    let (configs, policies) = runner_config(config, runner);
    let mut projects =
        crate::integration_tests::project_config::load_projects_from_visible_with_catalog(
            root,
            super::types::framework(runner),
            configs,
            visible_paths,
            tsconfig_catalog,
        )?;
    apply_explicit_policy_projects(root, configs, policies, &mut projects);
    Ok(projects)
}

pub(super) fn runner_projects_lossy_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
    visible_paths: &[PathBuf],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
) -> Vec<ConfigProject> {
    runner_projects_lossy_with_sources(root, config, runner, visible_paths, tsconfig, None)
}

pub(super) fn runner_projects_lossy_with_sources(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
    visible_paths: &[PathBuf],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Vec<ConfigProject> {
    let catalog =
        crate::codebase::ts_resolver::TsConfigCatalog::forced(root, tsconfig.clone(), None);
    if runner == TestRunner::Dotnet {
        return super::dotnet_projects::dotnet_projects_lossy_from_visible(
            root,
            config,
            visible_paths,
            sources,
        );
    }
    if runner == TestRunner::Swift {
        return super::swift_projects::swift_projects_from_visible(root, config, visible_paths);
    }
    if runner.is_language_frontend() {
        return super::lang_projects::language_projects(root, config, runner);
    }
    known_scopes(
        root,
        config,
        runner,
        visible_paths,
        &catalog,
        &Default::default(),
    )
    .unwrap_or_else(|_| explicit_policy_projects(root, config, runner))
}

pub(super) fn known_scopes(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
    visible_paths: &[PathBuf],
    tsconfig_catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
    first_error: &std::cell::OnceCell<String>,
) -> Result<Vec<ConfigProject>> {
    scopes_with_policy(
        root,
        config,
        runner,
        visible_paths,
        tsconfig_catalog,
        crate::integration_tests::project_config::DirectoryPolicy::KnownOnly(first_error),
    )
}

pub(super) fn scopes_with_policy(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
    visible_paths: &[PathBuf],
    tsconfig_catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
    policy: crate::integration_tests::project_config::DirectoryPolicy<'_>,
) -> Result<Vec<ConfigProject>> {
    let (configs, policies) = runner_config(config, runner);
    let mut projects = crate::integration_tests::project_config::load_with_directory_policy(
        root,
        super::types::framework(runner),
        configs,
        visible_paths,
        tsconfig_catalog,
        policy,
    )?;
    apply_explicit_policy_projects(root, configs, policies, &mut projects);
    Ok(projects)
}

pub(super) fn runner_config(
    config: &NoMistakesConfig,
    runner: TestRunner,
) -> (Option<&StringOrList>, &BTreeMap<String, TestProjectPolicy>) {
    match runner {
        TestRunner::Dotnet => unreachable!("dotnet projects are handled before runner_config"),
        TestRunner::Playwright => (
            config.tests.playwright.configs.as_ref(),
            &config.tests.playwright.projects,
        ),
        TestRunner::Vitest => (
            config.tests.vitest.configs.as_ref(),
            &config.tests.vitest.projects,
        ),
        TestRunner::Bun => (
            config.tests.bun.configs.as_ref(),
            &config.tests.bun.projects,
        ),
        TestRunner::Node => (None, &config.tests.node.projects),
        TestRunner::Jest => (
            config.tests.jest.configs.as_ref(),
            &config.tests.jest.projects,
        ),
        TestRunner::Swift => (None, &config.tests.swift.projects),
        TestRunner::Python
        | TestRunner::Go
        | TestRunner::Cargo
        | TestRunner::Rails
        | TestRunner::Php
        | TestRunner::Java
        | TestRunner::Kotlin
        | TestRunner::Elixir => unreachable!("language projects are handled before runner_config"),
        TestRunner::Dart => unreachable!("language projects are handled before runner_config"),
    }
}
