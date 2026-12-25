use super::file_diagnostics::suppress_checked_file;
use super::file_matching::FileMatcher;
use super::host::{ActionsRuleHost, FileSelection, SelectedRuleFiles};
use crate::test_timeout_literals::{
    check_source, compile_allow, CompiledOptions, Options, DEFAULT_INCLUDE, RULE_ID,
};
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use no_mistakes_rule_kernel::paths::{normalize_path, relative_slash_path};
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
        let entries: Vec<(String, String)> = raw
            .allow
            .iter()
            .map(|entry| {
                let file = entry.file.trim();
                let path = RepoPath::resolve_native_path(root, Path::new(file));
                let selected = matcher.is_match(&normalize_path(&path));
                (
                    if selected {
                        file.to_string()
                    } else {
                        String::new()
                    },
                    format!("{}#{}", file, entry.text.trim()),
                )
            })
            .collect();
        let missing = host.missing_file_findings(rule, "allow", &entries);
        let mut opts = compile_allow(&raw.allow);
        opts.config = host.config_entries(rule);
        findings.extend(missing);
        let files = matcher.select(&selected);
        findings.extend(scan_files(host, &opts, &files, defer_suppression));
    }
    sort_findings(&mut findings);
    Ok(findings)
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
    let disabled = host.file_disabled(path, RULE_ID);
    if !defer_suppression && disabled {
        return Vec::new();
    }
    let rel = relative_slash_path(host.root(), path);
    let mut findings = check_source(&rel, &source, opts);
    let file = (path, rel.as_str());
    suppress_checked_file(host, file, disabled, defer_suppression, &mut findings);
    findings
}
