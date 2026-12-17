use super::file_matching::FileMatcher;
use super::host::{ActionsRuleHost, FileSelection, SelectedRuleFiles};
use crate::test_timeout_literals::{
    check_source, compile_allow, CompiledOptions, Options, DEFAULT_INCLUDE, RULE_ID,
};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::read_language_source;
use no_mistakes_rule_kernel::validate_options::{includes, nonblank, option};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

pub fn check_with_files_and_sources(
    host: &impl ActionsRuleHost,
    all_files: &[PathBuf],
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let root = host.root();
    let mut findings = Vec::new();
    for rule in host.rule_applications(RULE_ID) {
        let raw: Options = rule.try_rule_options()?;
        validate_options(&raw)?;
        let SelectedRuleFiles {
            files: selected,
            roots,
        } = host.select_rule_files(rule, all_files, FileSelection::with_sources())?;
        if selected.is_empty() && host.skip_empty_allow_audit(rule, raw.allow.is_empty()) {
            continue;
        }
        let defaults = raw.include.is_empty();
        let matcher = FileMatcher::new(
            root,
            &roots,
            raw.include
                .iter()
                .map(String::as_str)
                .chain(DEFAULT_INCLUDE.iter().copied().filter(|_| defaults)),
        );
        if selected.is_empty() && matcher.is_err() {
            continue;
        }
        let matcher = matcher?;
        let selectors = opts_selectors(&raw.allow);
        let opts = compile_allow(&raw.allow);
        let files = matcher.select(&selected);
        findings.extend(scan_files(host, &opts, &files, defer_suppression));
        // A file-level disable means the rule never runs in that file, so it
        // is not evidence: the file must be inconclusive for the stale-entry
        // audit rather than counted as checked.
        let checked = files
            .iter()
            .filter(|path| !host.file_disabled(path, RULE_ID))
            .map(|path| relative_slash_path(root, path))
            .collect::<std::collections::BTreeSet<_>>();
        findings.extend(host.finish_unused_allow_audit(
            rule,
            "allow",
            &selectors,
            &opts.usage,
            &|index| {
                selectors[index]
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
    }
    sort_findings(&mut findings);
    Ok(findings)
}

fn opts_selectors(entries: &[crate::test_timeout_literals::AllowEntry]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| format!("{}#{}", entry.file.trim(), entry.text.trim()))
        .collect()
}

pub fn validate_options(opts: &Options) -> Result<()> {
    includes(RULE_ID, &opts.include)?;
    for (index, entry) in opts.allow.iter().enumerate() {
        let path = option("allow").index(index);
        nonblank(RULE_ID, path.clone().key("file"), &entry.file)?;
        nonblank(RULE_ID, path.clone().key("text"), &entry.text)?;
        nonblank(RULE_ID, path.key("reason"), &entry.reason)?;
    }
    Ok(())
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
    let Some(source) = read_language_source(host, path) else {
        return Vec::new();
    };
    if !defer_suppression && host.file_disabled(path, RULE_ID) {
        return Vec::new();
    }
    let rel = relative_slash_path(host.root(), path);
    let mut findings = check_source(&rel, &source, opts);
    if !defer_suppression {
        host.suppress_for_path(path, &mut findings);
    }
    findings
}
