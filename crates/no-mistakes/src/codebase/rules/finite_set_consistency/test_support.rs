use no_mistakes_rules_quality::finite_set_consistency::extract::{extract_yaml_sequence_value, extract_yaml_string_selector_value};
use std::collections::BTreeSet;

pub(super) fn extract_yaml_sequence(source: &str, key: &str) -> BTreeSet<String> {
    let Ok(value) = serde_yaml::from_str::<serde_yaml::Value>(source) else {
        return BTreeSet::new();
    };
    extract_yaml_sequence_value(&value, key)
}

pub(super) fn extract_yaml_string_selector(source: &str, selector: &str) -> BTreeSet<String> {
    let Ok(value) = serde_yaml::from_str::<serde_yaml::Value>(source) else {
        return BTreeSet::new();
    };
    extract_yaml_string_selector_value(&value, selector)
}

/// Run the rule as the dispatcher does, with its TypeScript facts prepared.
pub(super) fn check_prepared(
    root: &std::path::Path,
    config: &crate::config::v2::NoMistakesConfig,
    files: &[std::path::PathBuf],
) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
    let sources = crate::codebase::rules::source_store_for_files(files);
    let mut plan = crate::codebase::check_facts::CheckFactPlan::default();
    plan.graph.call_sites = true;
    let paths = super::configure_sources(root, config, &mut plan)?;
    let facts = crate::codebase::check_facts::collect_check_facts(root, paths, plan);
    super::check_with_files_sources_and_facts(root, config, files, &sources, Some(&facts))
}
