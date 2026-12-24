mod discovery;
mod filter;
mod prepared;
mod project_setups;
mod root_dir;
mod rule_targets;
mod runner_catalog;
mod runner_demand;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
pub(super) mod standalone;
mod vitest_setups;

use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use discovery::{build_globset, build_regexes, extract_test_property_strings, ConfigFile};
use std::path::{Path, PathBuf};

use discovery::{extract_property_strings, extract_test_regexes};
pub use filter::TestFilter;
pub(crate) use filter::{runner_test_filter, runner_test_filter_from_visible};
pub(super) use prepared::prepare_with_runner_facts;
pub(super) use project_setups::{
    explicit_project_setup_data, setup_contexts_for_test_precomputed, SelectedRunners,
};

pub(crate) use runner_demand::{needs_playwright_configs, needs_vitest_configs};

/// One finding for each Jest config whose `rootDir` cannot be read while a
/// matcher or setup file uses `<rootDir>`.
pub(super) fn unreadable_root_dir_findings(
    root: &Path,
    config: &NoMistakesConfig,
    visible_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Vec<crate::codebase::rules::RuleFinding> {
    let config_files = discovery::config_files_from_visible(root, config, visible_files);
    root_dir::unreadable_findings(root, &config_files, sources)
}

pub use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::setups::ConfigSetupData;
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
                    config,
                    &config_file.path,
                    visible_files.expect("prepared Vitest configs require an inventory"),
                    facts,
                )?);
                // An unsupported config cannot grant mocks from raw-text properties.
                continue;
            }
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
        let (base, drop_root_dir) =
            root_dir::matcher_base(&config_file.path, &source, root);
        let base = base.as_path();
        let includes = normalize_matcher_patterns(
            root,
            base,
            root_dir::keep_readable(config_file.includes(&source), drop_root_dir),
        );
        let excludes = normalize_matcher_patterns(
            root,
            base,
            root_dir::keep_readable(
                extract_test_property_strings(&source, "exclude"),
                drop_root_dir,
            ),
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
        let (base, drop_root_dir) = root_dir::matcher_base(&config_file, &source, root);
        let mut setups = extract_test_property_strings(&source, "setupFiles");
        setups.extend(extract_property_strings(&source, "setupFiles"));
        setups.extend(extract_property_strings(&source, "setupFilesAfterEnv"));
        for setup in root_dir::keep_readable(setups, drop_root_dir) {
            let path = resolve_setup_file(&base, &setup);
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
