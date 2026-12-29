use crate::codebase::rules::finite_set_consistency::{
    check_with_files_sources_and_facts, configure_sources,
};
use crate::codebase::ts_source::facts::literal_sets::{self, Target};
use no_mistakes_rules_quality::finite_set_consistency::extract::{
    extract_yaml_sequence_value, extract_yaml_string_selector_value,
};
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

fn declared(source: &str, target: Target) -> BTreeSet<String> {
    let path = std::path::Path::new("source.ts");
    let sets = no_mistakes_core::ast::with_program(path, source, |program, _| {
        literal_sets::collect(program, &BTreeSet::from([target.clone()]))
    })
    .unwrap();
    let set = sets.get(&target).cloned().unwrap_or_default();
    assert!(set.unsupported.is_empty(), "{set:?}");
    set.values
}

pub(super) fn extract_ts_string_union(source: &str, target: &str) -> BTreeSet<String> {
    declared(source, Target::StringUnion(target.to_string()))
}

pub(super) fn extract_ts_const_object_keys(source: &str, target: &str) -> BTreeSet<String> {
    declared(source, Target::ObjectKeys(target.to_string()))
}

pub(super) fn extract_ts_const_object_property(
    source: &str,
    target: &str,
    property: &str,
) -> BTreeSet<String> {
    let (name, property) = (target.to_string(), property.to_string());
    declared(source, Target::ObjectProperty { name, property })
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
    let paths = configure_sources(root, config, &mut plan)?;
    let facts = crate::codebase::check_facts::collect_check_facts(root, paths, plan);
    check_with_files_sources_and_facts(root, config, files, &sources, Some(&facts))
}
