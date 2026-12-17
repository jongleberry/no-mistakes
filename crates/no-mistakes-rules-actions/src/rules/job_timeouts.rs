use super::file_diagnostics::run_rule_applications;
use super::file_matching::FileMatcher;
use super::host::{ActionsRuleHost, FileSelection, SelectedRuleFiles};
use crate::job_timeouts::{
    check_parsed, compile_options, CompiledOptions, Options, DEFAULT_INCLUDE, RULE_ID,
};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::read_language_source;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

mod effort;
pub use effort::partner_scope;

#[cfg(test)]
mod tests;

pub fn check_with_files_and_sources_deferred(
    host: &impl ActionsRuleHost,
    all_files: &[PathBuf],
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let root = host.root();
    run_rule_applications(host, RULE_ID, |rule| {
        let raw: Options = rule.try_rule_options()?;
        let partner_cap = effort::certified_cap(host, rule)?;
        let SelectedRuleFiles {
            files: selected,
            roots,
        } = host.select_rule_files(rule, all_files, FileSelection::with_sources())?;
        let defaults = raw.include.is_empty();
        let matcher = FileMatcher::new(
            root,
            &roots,
            raw.include
                .iter()
                .map(String::as_str)
                .chain(DEFAULT_INCLUDE.iter().copied().filter(|_| defaults)),
        )?;
        let selectors = raw
            .allow
            .iter()
            .map(|entry| entry.job.clone())
            .collect::<Vec<_>>();
        let compiled = compile_options(raw, partner_cap);
        let files = matcher.select(&selected);
        let mut findings = scan_files(host, &compiled, &files, defer_suppression);
        // A file-level disable means the rule never runs in that file, so it
        // is not evidence: the file must be inconclusive for the stale-entry
        // audit rather than counted as checked.
        let checked = files
            .iter()
            .filter(|path| !host.file_disabled(path, RULE_ID))
            .map(|path| relative_slash_path(root, path))
            .collect::<std::collections::BTreeSet<_>>();
        let complete = !compiled.analysis_incomplete.load(Ordering::Relaxed);
        findings.extend(host.finish_unused_allow_audit(
            rule,
            "allow",
            &selectors,
            &compiled.usage,
            &|index| {
                complete
                    && selectors[index]
                        .rsplit_once('#')
                        .is_some_and(|(file, _)| checked.contains(file))
            },
            &|index| {
                selectors[index]
                    .rsplit_once('#')
                    .map_or(String::new(), |(file, _)| {
                        if matcher.is_match_repo_relative(file) {
                            file.to_string()
                        } else {
                            String::new()
                        }
                    })
            },
        ));
        Ok(findings)
    })
}

fn scan_files(
    host: &impl ActionsRuleHost,
    opts: &CompiledOptions,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    files
        .par_iter()
        .flat_map(|path| check_file(host, path, opts, defer_suppression))
        .collect()
}

fn check_file(
    host: &impl ActionsRuleHost,
    path: &Path,
    opts: &CompiledOptions,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    let rel = relative_slash_path(host.root(), path);
    let Some(source) = read_language_source(host, path) else {
        return Vec::new();
    };
    if !defer_suppression && host.has_disable_file_comment(&source, RULE_ID) {
        return Vec::new();
    }
    let mut findings = match host.parse_loaded_yaml(path, &source, false) {
        Ok(value) => check_parsed(&rel, &source, &value, opts),
        Err(err) => {
            opts.analysis_incomplete.store(true, Ordering::Relaxed);
            vec![RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.clone(),
                line: err.line,
                message: format!("{rel}: invalid YAML ({err})"),
                import: None,
                target: None,
            }]
        }
    };
    if !defer_suppression {
        host.suppress_for_path(path, &mut findings);
    }
    findings
}
