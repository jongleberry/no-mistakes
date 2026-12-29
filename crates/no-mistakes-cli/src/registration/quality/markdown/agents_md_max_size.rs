use anyhow::Result;
use no_mistakes_core::codebase::rules::{
    file_allowed_by_roots_and_skip, path_filter, skip_dir_set, sort_findings, target_roots,
};
use no_mistakes_core::codebase::ts_source::{discover_with_basenames, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub(crate) use no_mistakes_rules_quality::agents_md_max_size::RULE_ID;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod budget;
use budget::{scan, scan_advisories_with_sources_deferred, scan_with_sources};

const DEFAULT_MAX_LINES: usize = 200;
const DEFAULT_MAX_CHARS: usize = 12_000;
const DEFAULT_FILENAMES: &[&str] = &["AGENTS.md", "CLAUDE.md"];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) max_lines: Option<usize>,
    pub(crate) max_chars: Option<usize>,
    pub(crate) advisory_chars_remaining: Option<usize>,
    pub(crate) filenames: Option<Vec<String>>,
    pub(crate) roots: Option<Vec<PathBuf>>,
}

pub(crate) fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let skip = &config.filesystem.skip_directories;
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        let filenames = filenames_from_opts(&opts);
        let target_roots = target_roots(root, config, rule);
        let roots = roots_from_opts(&opts, root, &target_roots);
        let files: Vec<PathBuf> = roots
            .iter()
            .flat_map(|r| discover_with_basenames(r, skip, &filenames))
            .collect();
        let files = path_filter::filter_rule_files(root, config, rule, &files)?;
        findings.extend(scan(root, &opts, &files)?);
    }
    sort_findings(&mut findings);
    Ok(findings)
}

fn select_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &no_mistakes_core::config::v2::schema::RuleDef,
    opts: &Options,
    all_files: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let filenames = filenames_from_opts(opts);
    let target_roots = target_roots(root, config, rule);
    let roots = roots_from_opts(opts, root, &target_roots);
    let skip = skip_dir_set(config);
    let files: Vec<PathBuf> = all_files
        .iter()
        .filter(|p| {
            file_allowed_by_roots_and_skip(root, &skip, p, &roots)
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| filenames.contains(&n))
        })
        .cloned()
        .collect();
    path_filter::filter_rule_files(root, config, rule, &files)
}

pub(crate) fn advisories_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let mut advisories = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        if opts.advisory_chars_remaining.is_none() {
            continue;
        }
        let files = select_files(root, config, rule, &opts, all_files)?;
        advisories.extend(scan_advisories_with_sources_deferred(
            root,
            &opts,
            &files,
            sources,
            defer_suppression,
        )?);
    }
    sort_findings(&mut advisories);
    if !defer_suppression {
        no_mistakes_core::codebase::rules::suppress_rule_findings_with_sources(
            root,
            &mut advisories,
            sources,
        );
    }
    Ok(advisories)
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts = rule.try_rule_options()?;
        let files = select_files(root, config, rule, &opts, all_files)?;
        findings.extend(scan_with_sources(
            root,
            &opts,
            &files,
            sources,
            defer_suppression,
        )?);
    }
    sort_findings(&mut findings);
    Ok(findings)
}

fn filenames_from_opts(opts: &Options) -> Vec<&str> {
    opts.filenames
        .as_deref()
        .map(|v| v.iter().map(String::as_str).collect())
        .unwrap_or_else(|| DEFAULT_FILENAMES.to_vec())
}

fn roots_from_opts(opts: &Options, root: &Path, target_roots: &[PathBuf]) -> Vec<PathBuf> {
    opts.roots
        .as_deref()
        .map(|rs| {
            rs.iter()
                .map(|r| no_mistakes_core::config::resolve(root, r))
                .collect()
        })
        .unwrap_or_else(|| target_roots.to_vec())
}
