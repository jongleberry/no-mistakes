use super::file_diagnostics::{run_rule_applications, suppress_checked_file};
use super::file_matching::FileMatcher;
use super::host::{ActionsRuleHost, FileSelection, SelectedRuleFiles};
use crate::job_timeouts::{
    check_parsed, compile_options, CompiledOptions, Options, DEFAULT_INCLUDE, RULE_ID,
};
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::{normalize_path, relative_slash_path};
use no_mistakes_rule_kernel::source_access::read_language_source;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod effort;
mod shrink;
pub use effort::partner_scope;

#[cfg(test)]
mod tests;

pub fn check_with_files_and_sources_deferred(
    host: &impl ActionsRuleHost,
    all_files: &[PathBuf],
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let root = host.root();
    let mut findings = run_rule_applications(host, RULE_ID, |rule| {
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
        let missing_entries: Vec<(String, String)> = raw
            .allow
            .iter()
            .map(|entry| {
                let file = entry.job.rsplit_once('#').map_or("", |(file, _)| file);
                let path = RepoPath::resolve_native_path(root, Path::new(file));
                let file = if matcher.is_match(&normalize_path(&path)) {
                    file.to_string()
                } else {
                    String::new()
                };
                (file, entry.job.clone())
            })
            .collect();
        let missing = host.missing_file_findings(rule, "allow", &missing_entries);
        let mut compiled = compile_options(raw, partner_cap);
        compiled.config = host.config_entries(rule);
        let files = matcher.select(&selected);
        let mut findings = scan_files(host, &compiled, &files, defer_suppression);
        findings.extend(missing);
        Ok(findings)
    })?;
    findings.extend(shrink::findings(host)?);
    no_mistakes_rule_kernel::finding::sort_findings(&mut findings);
    Ok(findings)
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
    let disabled = host.has_disable_file_comment(&source, RULE_ID);
    if !defer_suppression && disabled {
        return Vec::new();
    }
    let mut findings = match host.parse_loaded_yaml(path, &source, false) {
        Ok(value) => check_parsed(&rel, &source, &value, opts),
        Err(err) => vec![RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.clone(),
            line: err.line,
            message: format!("{rel}: invalid YAML ({err})"),
            import: None,
            target: None,
        }],
    };
    let file = (path, rel.as_str());
    suppress_checked_file(host, file, disabled, defer_suppression, &mut findings);
    findings
}
