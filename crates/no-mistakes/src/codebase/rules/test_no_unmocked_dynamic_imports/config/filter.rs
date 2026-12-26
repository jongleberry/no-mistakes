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
    test_filter_with_targets(root, &files, None, &PreparedTargets::default(), true)
}

/// Match visible runner configs, omitting Vitest when prepared projects
/// already supply its test patterns and suite-specific exclusions.
pub(crate) fn runner_test_filter_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    visible_files: &[PathBuf],
    has_vitest: bool,
) -> Result<TestFilter> {
    let mut files = super::discovery::config_files_from_visible(root, config, visible_files);
    // Prepared projects already distinguish test.include from coverage.include.
    // The legacy matcher flattens nested properties and would add source files.
    if has_vitest {
        files.retain(|file| file.runner != super::discovery::Runner::Vitest);
    }
    test_filter_with_targets(root, &files, None, &PreparedTargets::default(), true)
}

/// The test files that this rule checks. `candidates` holds the matchers of the
/// prepared runner projects. With `default_names`, a test with a default name is checked
/// when no config in `config_files` has a matcher.
pub(super) fn rule_filter(
    root: &Path,
    config_files: &[ConfigFile],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    targets: &PreparedTargets,
    candidates: Vec<TestFilter>,
    default_names: bool,
) -> Result<TestFilter> {
    let targeted = !targets.includes.is_empty() || !targets.executions.is_empty();
    if targeted && targets.project_scope.is_empty() {
        return test_filter_with_targets(root, config_files, sources, targets, default_names);
    }
    let mut untargeted = PreparedTargets::default();
    untargeted.excludes.clone_from(&targets.excludes);
    let runner = test_filter_with_targets(root, config_files, sources, &untargeted, default_names)?;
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
    let selected = test_filter_with_targets(root, config_files, sources, targets, default_names)?;
    TestFilter::union(vec![scoped, selected], &targets.excludes)
}

fn test_filter_with_targets(
    root: &Path,
    config_files: &[ConfigFile],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    targets: &PreparedTargets,
    default_names: bool,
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
        let base = config_file.path.parent().unwrap_or(root);
        config_includes.extend(super::normalize_matcher_patterns(
            root,
            base,
            extract_test_property_strings(&source, "include"),
        ));
        config_includes.extend(super::normalize_matcher_patterns(
            root,
            base,
            extract_property_strings(&source, "testMatch"),
        ));
        include_regex.extend(extract_test_regexes(&source));
        excludes.extend(super::normalize_matcher_patterns(
            root,
            base,
            extract_test_property_strings(&source, "exclude"),
        ));
    }
    if has_rule_target_includes {
        include_regex.clear();
    } else if !config_includes.is_empty() || !include_regex.is_empty() {
        includes = config_includes;
    } else if default_names {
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
