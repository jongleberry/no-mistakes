use anyhow::Result;
use no_mistakes_core::codebase::rules::complexity::{is_supported_source, RULE_ID};
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::codebase::rules::target_roots;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::RuleSkipEntries;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig, Unanalyzable};
use no_mistakes_rules_quality::complexity::{CompiledComplexityOptions, ComplexityRuleOptions};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) fn validate_options(
    options: ComplexityRuleOptions,
) -> Result<CompiledComplexityOptions> {
    CompiledComplexityOptions::compile(options)
}

pub(super) struct Application<'a> {
    pub(super) rule: &'a RuleDef,
    pub(super) options: CompiledComplexityOptions,
    pub(super) filter: RulePathFilter,
    pub(super) target_files: Vec<PathBuf>,
    pub(super) unanalyzable: Unanalyzable,
}

pub(super) fn applications<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<Application<'a>>> {
    let rules = config.rule_applications(RULE_ID);
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let normalized_root = normalize_path(root);
    let unique_files: BTreeSet<PathBuf> = files.iter().map(|path| normalize_path(path)).collect();
    let file_slice: Vec<PathBuf> = unique_files.into_iter().collect();
    rules
        .into_iter()
        .map(|rule| build_application(&normalized_root, config, rule, &file_slice))
        .collect()
}

fn build_application<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    rule: &'a RuleDef,
    normalized_files: &[PathBuf],
) -> Result<Application<'a>> {
    let unanalyzable = config.effective_rule_analysis(rule)?.unanalyzable;
    let options = CompiledComplexityOptions::compile(rule.try_rule_options()?)?;
    let filter = RulePathFilter::new(root, config, rule)?;
    let targets = target_roots(root, config, rule);
    let skipped = RuleSkipEntries::new(
        root,
        &rule.include,
        &targets,
        &config.filesystem.skip_directories,
        normalized_files,
    );
    let target_files = normalized_files
        .iter()
        .filter(|path| is_supported_source(path) && filter.is_match(path))
        .filter(|path| !skipped.skips(path))
        .cloned()
        .collect();
    Ok(Application {
        rule,
        options,
        filter,
        target_files,
        unanalyzable,
    })
}
