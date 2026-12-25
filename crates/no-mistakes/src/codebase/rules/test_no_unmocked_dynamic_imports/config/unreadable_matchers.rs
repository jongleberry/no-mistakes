//! Jest options that are written but that the parser of `tests plan jest` cannot read.

mod readers;

use super::jest_projects;
use crate::codebase::check_facts::RunnerConfigFacts;
use crate::codebase::rules::RuleFinding;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::Path;

/// One finding for each Jest config that an entry reads, at its first option that
/// decides which tests run and that cannot be read. `check` runs each entry by itself
/// and merges equal findings, so one config has two only where entries lose different
/// things.
pub(super) fn findings(
    root: &Path,
    config: &NoMistakesConfig,
    paths: &[&Path],
    visible_files: &crate::fx::PathSet,
    facts: &RunnerConfigFacts,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for path in paths {
        let Some(projects) = jest_projects::projects(path, facts) else {
            if let Some(lost) = readers::lost(root, config, None, || Ok(true))? {
                findings.push(finding(root, path, ("config", 1), lost));
            }
            continue;
        };
        let mut unread = projects
            .iter()
            .flat_map(|project| {
                let matchers = jest_projects::matchers(project);
                matchers.unread.iter().map(move |unread| (project, matchers, unread))
            })
            .collect::<Vec<_>>();
        unread.sort_by_key(|(_, _, unread)| (unread.path.as_path() != *path, unread.line));
        for (project, matchers, unread) in unread {
            let has_setups = || Ok(!jest_projects::setup_files(project, visible_files).is_empty());
            if let Some(lost) = readers::lost(root, config, matchers.folder.as_deref(), has_setups)? {
                let at = (unread.key, unread.line as usize);
                findings.push(finding(root, &unread.path, at, lost));
                break;
            }
        }
    }
    Ok(findings)
}

fn finding(root: &Path, file: &Path, at: (&str, usize), lost: &str) -> RuleFinding {
    let (key, line) = at;
    let rel = crate::codebase::ts_source::relative_slash_path(root, file);
    let (name, fix) = match key {
        "config" => ("config".to_string(), "correct its syntax"),
        "rootDir" => ("`rootDir`".to_string(), "write it as a literal string"),
        _ => (format!("`{key}`"), "write the patterns as a literal list in the config object"),
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: super::super::RULE_ID.to_string(),
        file: rel.clone(),
        line,
        message: format!("{rel}:{line}: Jest {name} is unanalyzable, so {lost}; {fix}"),
        import: None,
        target: Some(key.to_string()),
    }
}
