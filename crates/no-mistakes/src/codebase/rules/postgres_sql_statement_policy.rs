use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "postgres-sql-statement-policy";

#[doc(hidden)]
pub fn needs_manifest_imports(config: &NoMistakesConfig) -> bool {
    manifest_rules(config).next().is_some()
}

fn manifest_rules(
    config: &NoMistakesConfig,
) -> impl Iterator<Item = &crate::config::v2::schema::RuleDef> {
    config.rule_applications(RULE_ID).into_iter().filter(|rule| {
        rule.options
            .get("planEvidence")
            .and_then(|plan| plan.get("scenarioManifests"))
            .is_some()
    })
}

#[doc(hidden)]
pub fn manifest_project_roots(root: &Path, config: &NoMistakesConfig) -> Vec<PathBuf> {
    let mut roots: Vec<_> = manifest_rules(config)
        .flat_map(|rule| super::target_roots(root, config, rule))
        .map(|path| crate::codebase::ts_resolver::normalize_path(&path))
        .collect();
    roots.sort();
    roots.dedup();
    roots
}
