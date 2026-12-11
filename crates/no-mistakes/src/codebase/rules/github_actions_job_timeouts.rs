use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{
    has_disable_file_comment, relative_slash_path, SourceStore,
};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub(crate) use no_mistakes_rules_actions::job_timeouts::Options;
use no_mistakes_rules_actions::job_timeouts::{check_parsed, compile_options, CompiledOptions};
pub(super) use no_mistakes_rules_actions::job_timeouts::DEFAULT_INCLUDE;
pub use no_mistakes_rules_actions::job_timeouts::RULE_ID;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod effort;
pub(super) use effort::partner_scope;

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::check_with_borrowed_source_store(root, config, all_files, check_with_files_and_sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    check_with_files_and_sources_deferred(root, config, all_files, sources, false)
}

pub fn check_with_files_and_sources_deferred(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    super::run_rule_applications(config, RULE_ID, |rule| {
        let raw: Options = rule.try_rule_options()?;
        let partner_cap = effort::certified_cap(config, rule)?;
        let (selected, roots) = super::selected_rule_files_with_roots_and_sources(
            root, config, rule, all_files, sources,
        )?;
        let defaults = raw.include.is_empty();
        let matcher = super::file_matching::FileMatcher::new(
            root,
            &roots,
            raw.include
                .iter()
                .map(String::as_str)
                .chain(DEFAULT_INCLUDE.iter().copied().filter(|_| defaults)),
        )?;
        let missing = super::allow_audit::missing_file_findings(
            root,
            config,
            rule,
            sources,
            "allow",
            raw.allow.iter().map(|entry| {
                let file = entry.job.rsplit_once('#').map_or("", |(file, _)| file);
                let path = RepoPath::resolve_native_path(root, Path::new(file));
                let file = if matcher.is_match(&normalize_path(&path)) {
                    file.to_string()
                } else {
                    String::new()
                };
                (file, entry.job.clone())
            }),
        );
        let compiled = compile_options(raw, partner_cap);
        let files = matcher.select(&selected);
        let mut findings = scan_files(root, &compiled, &files, sources, defer_suppression);
        findings.extend(missing);
        Ok(findings)
    })
}

fn scan_files(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    files
        .par_iter()
        .flat_map(|path| check_file(root, path, opts, sources, defer_suppression))
        .collect()
}

fn check_file(
    root: &Path,
    path: &Path,
    opts: &CompiledOptions,
    sources: &SourceStore,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    let rel = relative_slash_path(root, path);
    let Some(source) = super::read_language_source(sources, path) else {
        return Vec::new();
    };
    if !defer_suppression && has_disable_file_comment(&source, RULE_ID) {
        return Vec::new();
    }
    let mut findings = match sources.parse_loaded_yaml(path, &source, false) {
        Ok(value) => check_parsed(&rel, &source, &value, opts),
        Err(err) => vec![RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.clone(),
            line: err.line(),
            message: format!("{rel}: invalid YAML ({err})"),
            import: None,
            target: None,
        }],
    };
    if !defer_suppression {
        super::suppress_rule_findings_for_path(sources, path, &mut findings);
    }
    findings
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod effort_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod deferred_tests;
