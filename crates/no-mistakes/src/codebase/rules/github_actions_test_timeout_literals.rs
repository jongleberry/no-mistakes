use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_actions::test_timeout_literals::RULE_ID;
pub(crate) use no_mistakes_rules_actions::test_timeout_literals::{
    check_source, compile_allow, CompiledOptions, Options, DEFAULT_INCLUDE,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources, false)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let raw: Options = rule.try_rule_options()?;
        validate_options(&raw)?;
        let (selected, roots) = super::selected_rule_files_with_roots_and_sources(
            root, config, rule, all_files, sources,
        )?;
        if selected.is_empty()
            && (config.effective_unused_allow_policy(rule)
                == crate::config::v2::DisableDirectivePolicy::Ignore
                || config.missing_allow_audit_scope_incomplete
                || !sources.inventory_is_complete()
                || raw.allow.is_empty())
        {
            continue;
        }
        let defaults = raw.include.is_empty();
        let matcher = super::file_matching::FileMatcher::new(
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
        let missing = super::allow_audit::missing_file_findings(
            root,
            config,
            rule,
            sources,
            "allow",
            raw.allow.iter().map(|entry| {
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
            }),
        );
        let opts = compile_allow(&raw.allow);
        findings.extend(missing);
        let files = matcher.select(&selected);
        findings.extend(scan_files(root, &opts, &files, sources, defer_suppression));
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

pub(in crate::codebase::rules) fn validate_options(opts: &Options) -> Result<()> {
    use no_mistakes_rule_kernel::validate_options::{includes, nonblank, option};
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
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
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
    sources: &crate::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    let Some(source) = super::read_language_source(sources, path) else {
        return Vec::new();
    };
    if !defer_suppression
        && sources
            .suppressions_for_path(path)
            .is_some_and(|index| index.matching(RULE_ID, None, true).is_some())
    {
        return Vec::new();
    }
    let rel = relative_slash_path(root, path);
    let mut findings = check_source(&rel, &source, opts);
    if !defer_suppression {
        super::suppress_rule_findings_for_path(sources, path, &mut findings);
    }
    findings
}

#[cfg(test)]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "github_actions_test_timeout_literals/dispatch_fixture_tests.rs"]
mod dispatch_fixture_tests;
