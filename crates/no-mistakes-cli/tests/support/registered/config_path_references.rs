use crate::{codebase, config};
use codebase::rules::source_store_for_files;
use config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_register_quality::package_config::config_path_references::{
    diagnostics_with_files_and_sources, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> anyhow::Result<Vec<RuleFinding>> {
    let sources = source_store_for_files(files);
    diagnostics_with_files_and_sources(root, config, files, &sources, false)
        .map(|output| output.findings)
}

fn fixture_root(name: &str) -> PathBuf {
    codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/config-path-references")
            .join(name),
    )
}

fn rule_config(yaml: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(yaml).unwrap(),
        ..Default::default()
    });
    config
}

fn preset_config(root: &Path) -> NoMistakesConfig {
    serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap()).unwrap()
}

fn listed(root: &Path, rels: &[&str]) -> Vec<PathBuf> {
    rels.iter().map(|rel| root.join(rel)).collect()
}

mod knip_fixtures;
mod preset_paths;
mod presets_tests;
