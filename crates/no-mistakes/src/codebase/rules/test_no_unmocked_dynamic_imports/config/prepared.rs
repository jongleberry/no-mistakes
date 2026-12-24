use super::{ConfigSetupData, TestFilter};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub(in super::super) struct PreparedConfig {
    test_filter: TestFilter,
    setup_data: Vec<ConfigSetupData>,
    unreadable_matchers: Vec<crate::codebase::rules::RuleFinding>,
}

impl PreparedConfig {
    pub(in super::super) fn unreadable_matchers(&self) -> &[crate::codebase::rules::RuleFinding] {
        &self.unreadable_matchers
    }

    pub(in super::super) fn test_filter(&self) -> &TestFilter {
        &self.test_filter
    }

    pub(in super::super) fn setup_data(&self) -> &[ConfigSetupData] {
        &self.setup_data
    }
}

pub(in super::super) fn prepare_with_runner_facts(
    root: &Path,
    config: &NoMistakesConfig,
    visible_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::RunnerConfigFacts,
) -> Result<PreparedConfig> {
    prepare_inner(root, config, visible_files, sources, Some(facts))
}

pub(super) fn prepare_inner(
    root: &Path,
    config: &NoMistakesConfig,
    visible_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: Option<&crate::codebase::check_facts::RunnerConfigFacts>,
) -> Result<PreparedConfig> {
    let config_files =
        super::runner_catalog::config_files(root, config, visible_files, facts.is_some());
    let targets =
        super::rule_targets::prepare(root, config, facts.map(|facts| (visible_files, facts)))?;
    let visible_files = visible_files
        .iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .collect::<crate::fx::PathSet>();
    let mut setup_data = super::precompute_setup_data_from_config_files_from_visible(
        root,
        &config_files,
        &visible_files,
        sources,
        facts.map(|facts| (config, facts)),
    )?;
    setup_data.extend(super::explicit_project_setup_data(
        root,
        config,
        &visible_files,
    )?);
    setup_data.extend(targets.playwright_setup_data()?);
    let adds_candidates = |data: &&ConfigSetupData| {
        data.workspace
            || data.explicit_project
            || data.runner == super::discovery::Runner::Vitest
            || data.runner == super::discovery::Runner::Playwright
    };
    let candidates = setup_data
        .iter()
        .filter(adds_candidates)
        .map(|data| data.filter.clone())
        .collect();
    let test_filter =
        super::filter::rule_filter(root, &config_files, Some(sources), &targets, candidates)?;
    // A selection by runner project name does not use the Jest configs.
    let unreadable_matchers = if super::SelectedRunners::for_config(config).includes_all() {
        super::unreadable_matchers::findings(root, &config_files, sources)
    } else {
        Vec::new()
    };
    Ok(PreparedConfig {
        test_filter,
        setup_data,
        unreadable_matchers,
    })
}
