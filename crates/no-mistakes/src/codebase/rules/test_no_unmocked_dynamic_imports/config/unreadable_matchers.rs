//! Jest matchers that are written but that the rule cannot read.

mod readers;
mod visit;

use super::discovery::{ConfigFile, Runner};
use crate::codebase::rules::RuleFinding;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::Path;
use visit::unreadable;

/// One finding for each Jest config that an entry reads, at its first
/// matcher that is assigned, or is not a literal pattern or a list of them. `check`
/// runs each entry by itself and merges equal findings, so one config has two
/// only where entries lose different things.
pub(super) fn findings(
    root: &Path,
    config: &NoMistakesConfig,
    config_files: &[ConfigFile],
    visible_files: &crate::fx::PathSet,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for file in config_files.iter().filter(|file| file.runner == Runner::Jest) {
        let matchers = no_mistakes_rule_kernel::source_access::read_language_source(
            sources, &file.path,
        )
        .map(|source| unreadable(&file.path, &source))
        .unwrap_or_default();
        for matcher in matchers {
            let has_setups = || {
                super::setup_files_from_configs_inner(
                    root,
                    vec![file.path.clone()],
                    Some(visible_files),
                    Some(sources),
                )
                .map(|files| !files.is_empty())
            };
            let folder = matcher.folder(file.path.parent().unwrap_or(root));
            if let Some(lost) = readers::lost(root, config, folder.as_deref(), has_setups)? {
                let at = (matcher.key, matcher.line);
                findings.push(finding(root, &file.path, at, lost));
                break;
            }
        }
    }
    Ok(findings)
}

fn finding(root: &Path, file: &Path, at: (&str, usize), lost: &str) -> RuleFinding {
    let (key, line) = at;
    let rel = crate::codebase::ts_source::relative_slash_path(root, file);
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: super::super::RULE_ID.to_string(),
        file: rel.clone(),
        line,
        message: format!(
            "{rel}:{line}: Jest `{key}` is unanalyzable, so {lost}; write the patterns as a literal list in the config object"
        ),
        import: None,
        target: Some(key.to_string()),
    }
}

#[cfg(test)]
mod tests;
