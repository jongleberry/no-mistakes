use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub(crate) use no_mistakes_rules_actions::cache_key_policy::options;
pub use no_mistakes_rules_actions::cache_key_policy::RULE_ID;
use no_mistakes_rules_actions::cache_key_policy::{evaluate, hit, local_action_dir};
use std::path::Path;

mod execution;

#[doc(hidden)]
pub use execution::diagnostics_with_files_and_sources;
super::diagnostic_source_rule_entrypoints!();

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

pub(crate) fn collect_config_errors(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
    errors: &mut Vec<String>,
) {
    super::validate_options::collect_config_errors(
        root,
        config_path,
        config,
        RULE_ID,
        collect_application_errors,
        errors,
    );
}

pub(super) fn collect_application_errors(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &crate::config::v2::schema::RuleDef,
) -> Result<std::collections::BTreeSet<String>> {
    let mut app_errors = std::collections::BTreeSet::new();
    if let Err(error) = super::path_filter::RulePathFilter::new(root, config, rule) {
        app_errors.insert(format!("{error:#}"));
    }
    let opts = rule.strict_rule_options::<options::Options>()?;
    options::collect_errors(&opts, &mut app_errors);
    Ok(app_errors)
}

#[cfg(test)]
mod tests;
