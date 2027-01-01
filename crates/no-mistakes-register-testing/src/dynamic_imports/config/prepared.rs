use super::{ConfigSetupData, TestFilter};
use anyhow::Result;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(in super::super) struct PreparedConfig {
    test_filter: TestFilter,
    broad: Option<TestFilter>,
    sibling_bun: Vec<super::rule_targets::BunSelection>,
    executions: Vec<super::rule_targets::ExecutionGlobs>,
    setup_data: Vec<ConfigSetupData>,
    unreadable: super::unreadable_matchers::Unreadable,
    unresolved_vitest: BTreeMap<PathBuf, u32>,
}

impl PreparedConfig {
    pub(in super::super) fn runner_ownership(&self, rel: &str) -> (bool, bool) {
        use no_mistakes_core::integration_tests::types::Framework;
        let mut bun = false;
        // The CLI can evaluate a broad entry alone. Its files have already
        // passed test_filter. A real runner can own a file without setup files.
        let broad = match &self.broad {
            Some(filter) => filter.is_match(rel),
            None => self.executions.is_empty(),
        };
        let owns = |data: &ConfigSetupData| !data.unproven && data.filter_matches(rel);
        let mut other = broad && self.setup_data.iter().any(owns);
        for execution in &self.executions {
            if execution.filter.is_match(rel) {
                if execution.framework == Framework::Bun {
                    bun = true;
                } else {
                    other = true;
                }
            }
        }
        (bun, other)
    }

    pub(in super::super) fn separate_bun_run(&self, file: &Path, rel: &str) -> bool {
        self.sibling_bun
            .iter()
            .any(|(scope, project)| scope.is_match(file) && project.is_match(rel))
    }

    pub(in super::super) fn unreadable_matchers(
        &self,
    ) -> &[no_mistakes_core::codebase::rules::RuleFinding] {
        &self.unreadable.findings
    }

    /// Whether the setup files of a test may be those of a Jest config that is reported
    /// as unread. Its imports are not judged then, because their mocks are not known.
    pub(in super::super) fn setups_unknown(&self, root: &Path, file: &Path) -> bool {
        let rel = no_mistakes_core::codebase::ts_source::relative_slash_path(root, file);
        self.unreadable
            .unjudged
            .iter()
            .any(|tests| tests.may_name(file, &rel))
            && !self
                .setup_data
                .iter()
                .any(|data| data.filter.is_match(&rel))
    }

    pub(in super::super) fn test_filter(&self) -> &TestFilter {
        &self.test_filter
    }

    /// Vitest configs that were not fully read.
    pub(in super::super) fn unresolved_vitest(&self) -> &BTreeMap<PathBuf, u32> {
        &self.unresolved_vitest
    }

    pub(in super::super) fn setup_data(&self) -> &[ConfigSetupData] {
        &self.setup_data
    }
}

pub(in super::super) fn prepare_with_runner_facts(
    root: &Path,
    config: &NoMistakesConfig,
    visible_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::RunnerConfigFacts,
) -> Result<PreparedConfig> {
    prepare_inner(root, config, visible_files, sources, Some(facts))
}

pub(super) fn prepare_inner(
    root: &Path,
    config: &NoMistakesConfig,
    visible_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: Option<&no_mistakes_core::codebase::check_facts::RunnerConfigFacts>,
) -> Result<PreparedConfig> {
    let config_files =
        super::runner_catalog::config_files(root, config, visible_files, facts.is_some());
    let unresolved_vitest = config_files
        .iter()
        .filter(|file| file.runner == super::discovery::Runner::Vitest)
        .filter_map(|file| facts?.get(&file.path))
        .flat_map(|facts| facts.unresolved_vitest.clone())
        .collect();
    let mut targets =
        super::rule_targets::prepare(root, config, facts.map(|facts| (visible_files, facts)))?;
    let visible_files = visible_files
        .iter()
        .map(|path| no_mistakes_core::codebase::ts_resolver::normalize_path(path))
        .collect::<no_mistakes_core::fx::PathSet>();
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
    // Prepared projects already supply Vitest matchers. The text reader
    // would flatten coverage.include into the set of test entrypoints.
    let names_tests = facts.is_some_and(|facts| {
        super::vitest_setups::fallback_patterns(root, &config_files, facts, &mut targets.written)
    });
    let (jest, others): (Vec<_>, Vec<_>) = config_files
        .into_iter()
        .filter(|file| facts.is_none() || file.runner != super::discovery::Runner::Vitest)
        .partition(|file| file.runner == super::discovery::Runner::Jest && facts.is_some());
    let jest = jest
        .iter()
        .map(|file| file.path.as_path())
        .collect::<Vec<_>>();
    let mut unreadable = facts.map_or_else(
        || Ok(Default::default()),
        |facts| {
            let visible = &visible_files;
            super::unreadable_matchers::find(root, config, &jest, visible, facts, sources)
        },
    )?;
    setup_data.append(&mut unreadable.setup_data);
    // A test that a config only can own is not judged, so its patterns add none.
    let adds_candidates = |data: &&ConfigSetupData| {
        !data.unproven
            && (data.workspace
                || data.explicit_project
                || data.runner == super::discovery::Runner::Vitest
                || data.runner == super::discovery::Runner::Playwright
                || (data.runner == super::discovery::Runner::Jest && facts.is_some()))
    };
    let candidates = setup_data
        .iter()
        .filter(adds_candidates)
        .map(|data| data.filter.clone())
        .collect();
    let default_names = !names_tests
        && !facts.is_some_and(|facts| super::jest_projects::name_their_tests(&jest, facts));
    // Keep the broad test matcher independent of selectors. Otherwise a selector
    // can both hide tests outside its project and replace runs inside it.
    let separate = super::project_setups::all_runner_projects(config)
        && targets.executions.iter().any(|execution| {
            execution.framework == no_mistakes_core::integration_tests::types::Framework::Bun
        });
    let selected = separate.then(|| std::mem::take(&mut targets.executions));
    let test_filter = super::filter::rule_filter(
        root,
        &others,
        Some(sources),
        &targets,
        candidates,
        default_names,
    )?;
    let (test_filter, broad, executions) = if let Some(executions) = selected {
        let mut filters = vec![test_filter.clone()];
        filters.extend(executions.iter().map(|execution| execution.filter.clone()));
        (
            TestFilter::union(filters, &[])?,
            Some(test_filter),
            executions,
        )
    } else {
        (test_filter, None, targets.executions)
    };
    Ok(PreparedConfig {
        test_filter,
        broad,
        sibling_bun: super::rule_targets::sibling_bun(root, config)?,
        executions,
        setup_data,
        unreadable,
        unresolved_vitest,
    })
}
