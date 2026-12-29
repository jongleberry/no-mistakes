use crate::codebase::{
    dependencies::extract::is_indexable,
    rules::{path_filter::RulePathFilter, selected_rule_files, RuleGlobFilter},
    ts_source::relative_slash_path,
};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "postgres-lock-written-rows-only";
pub(crate) const REDUNDANT_PRELOCK: &str = "redundant-prelock";
pub(crate) const SHARE_LOCK_THEN_WRITE: &str = "share-lock-then-write";

const DEFAULT_EMBEDDED_CHECKS: &[&str] = &[
    "lock-without-write",
    "lock-without-key-predicate",
    "lock-before-unrelated-work",
    "wide-table-lock",
    "explicit-table-lock",
    "lock-without-timeout",
    "annotation-claims-lock",
];
const OPT_IN_EMBEDDED_CHECKS: &[&str] = &[REDUNDANT_PRELOCK, SHARE_LOCK_THEN_WRITE];

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LockCatalogOptions {
    schema_catalog_path: String,
    include: Vec<String>,
    exclude: Vec<String>,
    checks: BTreeMap<String, String>,
}

fn embedded_checks_enabled(checks: &BTreeMap<String, String>) -> bool {
    DEFAULT_EMBEDDED_CHECKS
        .iter()
        .any(|check| checks.get(*check).map(String::as_str) != Some("ignore"))
        || OPT_IN_EMBEDDED_CHECKS.iter().any(|check| {
            checks
                .get(*check)
                .is_some_and(|mode| mode.as_str() != "ignore")
        })
}

fn selects_embedded_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    options: &LockCatalogOptions,
) -> Result<bool> {
    let filter = RuleGlobFilter::new(RULE_ID, &options.include, &options.exclude)?;
    Ok(selected_rule_files(root, config, rule, files)?
        .iter()
        .any(|path| is_indexable(path) && filter.includes(&relative_slash_path(root, path))))
}

pub(crate) fn requires_schema_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
) -> Result<bool> {
    let options: LockCatalogOptions = rule.try_rule_options()?;
    let path = &options.schema_catalog_path;
    Ok(!path.is_empty()
        && embedded_checks_enabled(&options.checks)
        && RulePathFilter::matches_path(root, config, rule, path)?
        && selects_embedded_files(root, config, rule, files, &options)?)
}

pub(crate) fn uses_migration_evidence(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
) -> Result<bool> {
    let options: LockCatalogOptions = rule.try_rule_options()?;
    Ok(embedded_checks_enabled(&options.checks)
        && selects_embedded_files(root, config, rule, files, &options)?)
}
