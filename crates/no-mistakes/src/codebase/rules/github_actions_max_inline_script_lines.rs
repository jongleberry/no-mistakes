use super::github_actions_workflow_files::gha_kind;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_actions::max_inline_script_lines::RULE_ID;
pub(in crate::codebase::rules) use no_mistakes_rules_actions::max_inline_script_lines::{
    check_parsed, finding, validate_options, Options,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

super::borrowed_source_rule_entrypoints!();

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

pub(crate) fn check_with_files_sources_and_deferred_suppression(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let mut findings = super::run_rule_applications(config, RULE_ID, |rule| {
        let opts: Options = rule.try_rule_options()?;
        validate_options(&opts)?;
        let files = super::selected_rule_files(root, config, rule, files)?;
        Ok(files.par_iter().flat_map(|path| {
            let rel = relative_slash_path(root, path);
            let Some(action) = gha_kind(&rel) else { return Vec::new() };
            match sources.read_path(path) {
                Ok(source) => match sources.parse_loaded_yaml(path, &source, true) {
                    Ok(value) => check_parsed(&rel, &source, &value, action, opts.max_lines),
                    Err(error) => vec![finding(&rel, error.line(), format!(
                        "Invalid YAML ({error}); fix the YAML so inline script length can be checked."
                    ))],
                },
                Err(error) => super::github_actions_workflow_files::unreadable_finding(
                    &error, defer_suppression, |line| finding(&rel, line,
                        format!("Cannot read GitHub Actions YAML as UTF-8 ({error}); restore a readable file so inline script length can be checked.")),
                ).into_iter().collect(),
            }
        }).collect())
    })?;
    if !defer_suppression {
        super::suppress_rule_findings_with_sources(root, &mut findings, sources);
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
