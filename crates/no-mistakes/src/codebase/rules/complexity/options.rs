use super::RULE_ID;
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use no_mistakes_rules_quality::complexity::{CompiledComplexityOptions, ComplexityRuleOptions};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(in crate::codebase::rules) fn validate_options(
    options: ComplexityRuleOptions,
) -> Result<CompiledComplexityOptions> {
    CompiledComplexityOptions::compile(options)
}

pub(in crate::codebase::rules) fn is_ts_js_source(path: &Path) -> bool {
    if !crate::codebase::dependencies::extract::is_indexable(path) {
        return false;
    }
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    !(name.ends_with(".d.ts") || name.ends_with(".d.mts") || name.ends_with(".d.cts"))
}

pub(super) fn is_rust_source(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("rs")
}

pub(in crate::codebase::rules) fn is_supported_source(path: &Path) -> bool {
    is_ts_js_source(path)
        || is_rust_source(path)
        || matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("cs" | "swift" | "kt" | "kts" | "java" | "rb" | "php" | "go" | "py")
        )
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
    let root = normalized_root.as_path();
    let normalized_files: Vec<PathBuf> = files
        .iter()
        .map(|path| normalize_path(path))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut applications = Vec::new();
    for rule in rules {
        let raw_options: ComplexityRuleOptions = rule.try_rule_options()?;
        let unanalyzable = config.effective_rule_analysis(rule)?.unanalyzable;
        let options = CompiledComplexityOptions::compile(raw_options)?;
        let filter = RulePathFilter::new(root, config, rule)?;
        let targets = crate::codebase::rules::target_roots(root, config, rule);
        let skipped = crate::codebase::ts_source::RuleSkipEntries::new(
            root,
            &rule.include,
            &targets,
            &config.filesystem.skip_directories,
            &normalized_files,
        );
        let target_files = normalized_files
            .iter()
            .filter(|path| is_supported_source(path) && filter.is_match(path))
            .filter(|path| !skipped.skips(path))
            .cloned()
            .collect();
        applications.push(Application {
            rule,
            options,
            filter,
            target_files,
            unanalyzable,
        });
    }
    Ok(applications)
}
