mod discovery;
mod filter;
mod jest_projects;
mod prepared;
mod project_setups;
mod rule_targets;
mod runner_catalog;
mod runner_demand;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
pub(super) mod standalone;
mod unjudged;
mod unreadable_matchers;
mod vitest_setups;

use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use discovery::{build_globset, build_regexes, extract_test_property_strings, ConfigFile};
use std::path::{Path, PathBuf};

use discovery::{extract_property_strings, extract_test_regexes};
pub use filter::TestFilter;
pub(crate) use filter::{runner_test_filter, runner_test_filter_from_visible};
pub(super) use prepared::prepare_with_runner_facts;
pub(super) use project_setups::{executions, explicit_project_setup_data, SelectedRunners};

#[cfg(test)]
pub(super) use project_setups::setup_contexts_for_test_precomputed;
pub(crate) use runner_catalog::jest_config_paths;
pub(crate) use runner_demand::{needs_playwright_configs, needs_vitest_configs};

pub(super) type ConfigSetupData =
    no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::setups::ConfigSetupData<
        crate::codebase::rules::runtime_aliases::Aliases,
    >;
fn precompute_setup_data_from_config_files_from_visible(
    root: &Path,
    config_files: &[ConfigFile],
    visible_files: &crate::fx::PathSet,
    sources: &crate::codebase::ts_source::SourceStore,
    runner_facts: Option<(
        &NoMistakesConfig,
        &crate::codebase::check_facts::RunnerConfigFacts,
    )>,
) -> Result<Vec<ConfigSetupData>> {
    precompute_setup_data_from_config_files_inner(
        root,
        config_files,
        Some(visible_files),
        Some(sources),
        runner_facts,
    )
}

fn precompute_setup_data_from_config_files_inner(
    root: &Path,
    config_files: &[ConfigFile],
    visible_files: Option<&crate::fx::PathSet>,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    runner_facts: Option<(
        &NoMistakesConfig,
        &crate::codebase::check_facts::RunnerConfigFacts,
    )>,
) -> Result<Vec<ConfigSetupData>> {
    let mut result = Vec::new();
    for config_file in config_files {
        if config_file.runner == discovery::Runner::Vitest {
            if let Some((config, facts)) = runner_facts {
                result.extend(vitest_setups::from_facts(
                    root,
                    config,
                    &config_file.path,
                    visible_files.expect("prepared Vitest configs require an inventory"),
                    facts,
                )?);
                // An unsupported config cannot grant mocks from raw-text properties.
                continue;
            }
        }
        if let (discovery::Runner::Jest, Some((_, facts))) = (config_file.runner, runner_facts) {
            let visible = visible_files.expect("prepared Jest configs require an inventory");
            result.extend(jest_projects::setup_data(
                root,
                &config_file.path,
                visible,
                facts,
            )?);
            continue;
        }
        let source = match sources {
            Some(sources) => no_mistakes_rule_kernel::source_access::read_language_source(
                sources,
                &config_file.path,
            )
            .ok_or(anyhow::anyhow!(
                "failed to read {}",
                config_file.path.display()
            ))?
            .to_string(),
            None => std::fs::read_to_string(&config_file.path)?,
        };
        let base = config_file.path.parent().unwrap_or(root);
        let includes = normalize_matcher_patterns(root, base, config_file.includes(&source));
        let excludes = normalize_matcher_patterns(
            root,
            base,
            extract_test_property_strings(&source, "exclude"),
        );
        let filter = TestFilter {
            alternatives: Vec::new(),
            include: build_globset(&includes)?,
            include_regex: build_regexes(&extract_test_regexes(&source))?,
            exclude: build_globset(&excludes)?,
            required: None,
        };
        let setup_files = setup_files_from_configs_inner(
            root,
            vec![config_file.path.clone()],
            visible_files,
            sources,
        );
        let setup_files = setup_files?;
        result.push(ConfigSetupData {
            aliases: None,
            workspace: false,
            filter,
            setup_files,
            explicit_project: false,
            runner: config_file.runner,
            project_name: None,
            unproven: false,
        });
    }
    Ok(result)
}

use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::paths::{
    normalize_matcher_patterns, resolve_setup_file,
};
fn setup_files_from_configs_inner(
    root: &Path,
    config_files: Vec<PathBuf>,
    visible_files: Option<&crate::fx::PathSet>,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for config_file in config_files {
        let source = match sources {
            Some(sources) => {
                no_mistakes_rule_kernel::source_access::read_language_source(sources, &config_file)
                    .ok_or(anyhow::anyhow!("failed to read {}", config_file.display()))?
                    .to_string()
            }
            None => std::fs::read_to_string(&config_file)?,
        };
        let base = config_file.parent().unwrap_or(root);
        let mut setups = extract_test_property_strings(&source, "setupFiles");
        setups.extend(extract_property_strings(&source, "setupFiles"));
        setups.extend(extract_property_strings(&source, "setupFilesAfterEnv"));
        for setup in setups {
            let path = resolve_setup_file(base, &setup);
            let path = crate::codebase::ts_resolver::normalize_path(&path);
            if visible_files.map_or_else(|| path.exists(), |visible| visible.contains(&path)) {
                files.push(path);
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    files.retain(|path| seen.insert(path.clone()));
    Ok(files)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod prepared_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "config_tests.rs"]
mod setup_paths;
