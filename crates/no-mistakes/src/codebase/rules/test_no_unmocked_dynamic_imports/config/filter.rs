use super::discovery::{
    build_globset, build_regexes, config_files, extract_property_strings,
    extract_test_property_strings, extract_test_regexes, ConfigFile,
};
use super::rule_targets::PreparedTargets;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub use crate::codebase::testing_analysis::runner_filter::TestFilter;

/// The test files that the runner configs name. Every command and every other
/// rule classifies files with this filter, so no rule entry has a say in it.
pub(crate) fn runner_test_filter(root: &Path, config: &NoMistakesConfig) -> Result<TestFilter> {
    let files = config_files(root, config);
    test_filter_with_targets(root, &files, None, &PreparedTargets::default())
}

/// [`runner_test_filter`] over the inventory of the request.
pub(crate) fn runner_test_filter_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    visible_files: &[PathBuf],
) -> Result<TestFilter> {
    let files = super::discovery::config_files_from_visible(root, config, visible_files);
    test_filter_with_targets(root, &files, None, &PreparedTargets::default())
}

/// The test files that this rule checks. `candidates` holds the matchers of the
/// prepared runner projects.
pub(super) fn rule_filter(
    root: &Path,
    config_files: &[ConfigFile],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    targets: &PreparedTargets,
    candidates: Vec<TestFilter>,
) -> Result<TestFilter> {
    let targeted = !targets.includes.is_empty() || !targets.executions.is_empty();
    if targeted && targets.project_scope.is_empty() {
        return test_filter_with_targets(root, config_files, sources, targets);
    }
    let mut untargeted = PreparedTargets::default();
    untargeted.excludes.clone_from(&targets.excludes);
    let runner = test_filter_with_targets(root, config_files, sources, &untargeted)?;
    let mut filters = candidates;
    if targets.project_scope.is_empty() {
        filters.push(runner);
        return TestFilter::union(filters, &targets.excludes);
    }
    // A test can belong to a runner whose matcher the raw configs do not show,
    // so a project also keeps the files with a default test name.
    let named = crate::codebase::dependencies::VITEST_JEST_TEST_GLOBS;
    filters.push(TestFilter {
        include: build_globset(&named.iter().map(ToString::to_string).collect::<Vec<_>>())?,
        ..runner.clone()
    });
    filters.push(runner);
    let mut scoped = TestFilter::union(filters, &targets.excludes)?;
    scoped.required = Some(build_globset(&targets.project_scope)?);
    if !targeted {
        return Ok(scoped);
    }
    let selected = test_filter_with_targets(root, config_files, sources, targets)?;
    TestFilter::union(vec![scoped, selected], &targets.excludes)
}

fn test_filter_with_targets(
    root: &Path,
    config_files: &[ConfigFile],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    targets: &PreparedTargets,
) -> Result<TestFilter> {
    let mut includes = targets.includes.clone();
    let mut excludes = targets.excludes.clone();
    let has_rule_target_includes = !includes.is_empty() || !targets.executions.is_empty();
    let alternatives = targets
        .executions
        .iter()
        .map(|execution| {
            Ok(TestFilter {
                alternatives: Vec::new(),
                include: build_globset(&execution.include)?,
                include_regex: Vec::new(),
                exclude: build_globset(&execution.exclude)?,
                required: (!execution.scope.is_empty())
                    .then(|| build_globset(&execution.scope))
                    .transpose()?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let mut include_regex = Vec::new();
    let mut config_includes = Vec::new();
    // Selected runner projects already carry their effective include/exclude
    // pairs. Re-reading raw config exclusions here would let one project veto
    // a test executed by another project in the same config file.
    let mut unusable_config = false;
    for config_file in config_files.iter().filter(|_| alternatives.is_empty()) {
        let source = match sources {
            Some(sources) => no_mistakes_rule_kernel::source_access::read_language_source(
                sources,
                &config_file.path,
            )
            .ok_or_else(|| anyhow::anyhow!("failed to read {}", config_file.path.display()))?
            .to_string(),
            None => std::fs::read_to_string(&config_file.path)?,
        };
        // A config whose rootDir cannot be read while a pattern uses <rootDir>
        // selects nothing: its tests cannot be checked against a partial setup
        // list, and the default test names are no answer for it either.
        // `<rootDir>` is a Jest token: Vitest and Playwright configs extract
        // flat, exactly as before, and are never parsed for this.
        let reading = (config_file.runner == super::discovery::Runner::Jest).then(|| {
            crate::integration_tests::test_config::jest::root_dir::read_jest_config(
                &config_file.path,
                &source,
            )
        });
        if reading
            .as_ref()
            .is_some_and(|reading| super::root_dir::config_unusable(reading, &source))
        {
            unusable_config = true;
            continue;
        }
        let drop_root_dir = reading
            .as_ref()
            .is_some_and(super::root_dir::drop_root_dir_patterns);
        let groups = match reading.as_ref() {
            Some(reading) => {
                super::matcher_groups::matcher_groups(&config_file.path, &source, root, reading)
            }
            None => super::matcher_groups::flat_groups(&config_file.path, &source, root),
        };
        config_includes.extend(super::matcher_groups::anchored_patterns(
            root,
            &groups,
            drop_root_dir,
            |text| extract_test_property_strings(text, "include"),
        ));
        config_includes.extend(super::matcher_groups::anchored_patterns(
            root,
            &groups,
            drop_root_dir,
            |text| extract_property_strings(text, "testMatch"),
        ));
        include_regex.extend(extract_test_regexes(&source));
        excludes.extend(super::matcher_groups::anchored_patterns(
            root,
            &groups,
            drop_root_dir,
            |text| extract_test_property_strings(text, "exclude"),
        ));
    }
    if has_rule_target_includes {
        include_regex.clear();
    } else if !config_includes.is_empty() || !include_regex.is_empty() {
        includes = config_includes;
    } else if !unusable_config {
        includes = crate::codebase::dependencies::VITEST_JEST_TEST_GLOBS
            .iter()
            .map(|s| (*s).to_string())
            .collect();
    }
    Ok(TestFilter {
        alternatives,
        include: build_globset(&includes)?,
        include_regex: build_regexes(&include_regex)?,
        exclude: build_globset(&excludes)?,
        required: None,
    })
}
