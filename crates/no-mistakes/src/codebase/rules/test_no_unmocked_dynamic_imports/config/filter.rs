use super::discovery::{
    build_globset, build_regexes, extract_property_strings, extract_test_property_strings,
    extract_test_regexes, ConfigFile,
};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_testing_engine::test_no_unmocked_dynamic_imports::paths::normalize_matcher_patterns;
use std::path::{Path, PathBuf};

pub use crate::codebase::testing_analysis::runner_filter::TestFilter;

/// Match visible runner configs, omitting Vitest when prepared projects
/// already supply its test patterns and suite-specific exclusions.
pub fn runner_test_filter_from_visible(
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
    test_filter_from_configs(root, &files, None, true)
}

fn test_filter_from_configs(
    root: &Path,
    config_files: &[ConfigFile],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    default_names: bool,
) -> Result<TestFilter> {
    let mut include_regex = Vec::new();
    let mut config_includes = Vec::new();
    let mut excludes = Vec::new();
    for config_file in config_files {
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
        config_includes.extend(normalize_matcher_patterns(
            root,
            base,
            extract_test_property_strings(&source, "include"),
        ));
        let roots = extract_property_strings(&source, "rootDir");
        let jest_root = match (config_file.runner, roots.as_slice()) {
            (super::discovery::Runner::Jest, [dir]) =>
                Some(crate::codebase::ts_resolver::normalize_path(&base.join(dir))),
            _ => None,
        };
        config_includes.extend(normalize_matcher_patterns(
            root,
            jest_root.as_deref().unwrap_or(base),
            extract_property_strings(&source, "testMatch"),
        ));
        include_regex.extend(extract_test_regexes(&source));
        excludes.extend(normalize_matcher_patterns(
            root,
            base,
            extract_test_property_strings(&source, "exclude"),
        ));
    }
    let includes = if !config_includes.is_empty() || !include_regex.is_empty() {
        config_includes
    } else if default_names {
        crate::codebase::dependencies::VITEST_JEST_TEST_GLOBS
            .iter()
            .map(|s| (*s).to_string())
            .collect()
    } else {
        Vec::new()
    };
    Ok(TestFilter {
        alternatives: Vec::new(),
        include: build_globset(&includes)?,
        include_regex: build_regexes(&include_regex)?,
        exclude: build_globset(&excludes)?,
        required: None,
    })
}

#[cfg(test)]
#[test]
fn nested_jest_filter_uses_declared_root() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(Path::new(env!("CARGO_MANIFEST_DIR")), "../../test-cases/codebase-analysis/review-163/fixture"),
    );
    let filter = test_filter_from_configs(&root, &[ConfigFile {
        path: no_mistakes_invocation::RepoPath::resolve_os_path(&root, "config/jest.config.js"), runner: super::discovery::Runner::Jest
    }], None, true).unwrap();
    assert!(filter.is_match("tests/login.check.ts"));
    assert!(!filter.is_match("config/tests/login.check.ts"));
}
