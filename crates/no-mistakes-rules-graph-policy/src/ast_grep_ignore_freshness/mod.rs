use anyhow::Result;
use no_mistakes_core::codebase::rules::{path_filter, selected_files};
use no_mistakes_core::codebase::structured_value::YamlDocuments;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "ast-grep-ignore-freshness";

mod entries;
mod globs;
mod scan;
mod select;
mod source_comments;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    /// Rule YAML files, rule directories, or `sgconfig` files. Empty uses
    /// `sgconfig.yml` / `sgconfig.yaml` at the repository root and their `ruleDirs`.
    pub(crate) files: Vec<String>,
    /// Tracked source globs to scan for inline ast-grep ignore directives.
    pub(crate) source_include: Vec<String>,
    /// Tracked source globs to exclude when scanning inline ast-grep ignore directives.
    pub(crate) source_exclude: Vec<String>,
}

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<Options>().map(|_| ())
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
    selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        scan(root, config, rule, &opts, all_files, sources)
    })
}

fn scan(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    opts: &Options,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    let source_include =
        path_filter::GlobMatcher::new(&opts.source_include, &format!("{RULE_ID} sourceInclude"))?;
    let source_exclude =
        path_filter::GlobMatcher::new(&opts.source_exclude, &format!("{RULE_ID} sourceExclude"))?;
    let tracked: Vec<String> = all_files
        .iter()
        .filter(|path| path.starts_with(root))
        .map(|path| relative_slash_path(root, path))
        .filter(|relative| !relative.is_empty())
        .collect();
    let tracked_set: BTreeSet<&str> = tracked.iter().map(String::as_str).collect();
    let loaded = scan::load(root, &opts.files, &tracked, &tracked_set, sources);
    let mut findings = loaded.findings;
    let paths: Vec<PathBuf> = loaded
        .parsed
        .iter()
        .map(|item| no_mistakes_core::config::resolve(root, Path::new(&item.relative)))
        .collect();
    let allowed = path_filter::filter_rule_files(root, config, rule, &paths)?;
    let allowed_set: BTreeSet<_> = allowed
        .iter()
        .map(|path| relative_slash_path(root, path))
        .collect();
    for item in &loaded.parsed {
        if allowed_set.contains(&item.relative) {
            findings.extend(ignore_findings(
                &item.relative,
                &item.source,
                &item.documents,
                &item.project,
                &tracked,
            ));
        }
    }
    if !opts.source_include.is_empty() {
        findings.extend(source_comments::scan(&source_comments::SourceScan {
            root,
            config,
            rule,
            parsed: &loaded.parsed,
            broken_projects: &loaded.broken_projects,
            tracked: &tracked,
            source_include: &source_include,
            source_exclude: &source_exclude,
            sources,
        })?);
    }
    Ok(findings)
}

fn ignore_findings(
    relative: &str,
    source: &str,
    documents: &YamlDocuments,
    project: &str,
    tracked: &[String],
) -> Vec<RuleFinding> {
    entries::ignores_all(documents.indexed_values(), source)
        .into_iter()
        .filter_map(|entry| ignore_finding(relative, project, entry, tracked))
        .collect()
}

fn ignore_finding(
    relative: &str,
    project: &str,
    entry: entries::IgnoreEntry,
    tracked: &[String],
) -> Option<RuleFinding> {
    if entry.invalid_shape {
        return Some(finding(
            relative,
            entry.line,
            "ast-grep ignores entry is not a string or {glob, caseInsensitive} mapping, so it matches no tracked path. Use one of those forms.".to_string(),
            Some("ignores".to_string()),
        ));
    }
    match globs::matches_tracked(&entry.pattern, entry.case_insensitive, project, tracked) {
        Ok(true) => None,
        Ok(false) => Some(finding(
            relative,
            entry.line,
            format!(
                "ast-grep ignore `{}` matches no tracked path. Delete the entry or restore a tracked file that matches it.",
                entry.pattern
            ),
            Some(entry.pattern),
        )),
        Err(()) => Some(finding(
            relative,
            entry.line,
            format!(
                "ast-grep ignore `{}` is not a valid glob, so it matches no tracked path. Replace it with a valid ignore glob.",
                entry.pattern
            ),
            Some(entry.pattern),
        )),
    }
}

pub(super) fn finding(
    file: &str,
    line: usize,
    message: String,
    target: Option<String>,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message,
        import: None,
        target,
    }
}

#[cfg(test)]
mod source_comments_tests;
#[cfg(test)]
mod source_reuse_tests;
