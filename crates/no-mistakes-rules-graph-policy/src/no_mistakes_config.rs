use anyhow::Result;
use no_mistakes_core::codebase::rules::no_mistakes_config::{field, paths};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod context;
mod globs;
mod limits;
pub(crate) mod options;
mod paths_lint;
mod routes;

pub const RULE_ID: &str = "no-mistakes-config";

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<options::Options>()?.validate()
}

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    if !config.rule_configured(RULE_ID) {
        return Ok(Vec::new());
    }
    let tracked = tracked_rels(root, all_files);
    let context = context::Context::new(root, config, all_files, sources);
    let mut findings = paths_lint::lint(root, config, &tracked, &context)?;
    findings.extend(globs::lint(config, &tracked, &context)?);
    findings.extend(limits::lint(config, &context));
    findings.extend(routes::lint(config, &tracked, &context)?);
    no_mistakes_core::codebase::rules::sort_findings(&mut findings);
    Ok(findings)
}

fn tracked_rels(root: &Path, all_files: &[PathBuf]) -> BTreeSet<String> {
    all_files
        .iter()
        .map(|path| relative_slash_path(root, path))
        .filter(|rel| !rel.is_empty())
        .collect()
}

pub(crate) use no_mistakes_core::codebase::rules::configured_root::config_rel;

#[cfg(test)]
mod location_tests;
#[cfg(test)]
mod routes_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod selector_tests;
