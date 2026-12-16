use super::{Options, DEFAULT_MAX_CHARS, DEFAULT_MAX_LINES};
use crate::codebase::ts_source::SourceStore;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::agents_md_max_size::{
    check_advisory_content, check_content_with_deferred_suppression,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn scan(root: &Path, opts: &Options, files: &[PathBuf]) -> Result<Vec<RuleFinding>> {
    let sources = crate::codebase::rules::source_store_for_files(files);
    scan_with_sources(root, opts, files, &sources, false)
}

pub(super) fn scan_with_sources(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let max_lines = opts.max_lines.unwrap_or(DEFAULT_MAX_LINES);
    let max_chars = opts.max_chars.unwrap_or(DEFAULT_MAX_CHARS);
    let mut findings: Vec<RuleFinding> = files
        .par_iter()
        .flat_map(|path| {
            let Some(content) =
                no_mistakes_rule_kernel::source_access::read_language_source(sources, path)
            else {
                return Vec::new();
            };
            check_content_with_deferred_suppression(
                path,
                root,
                max_lines,
                max_chars,
                &content,
                defer_suppression,
            )
        })
        .collect();
    findings.sort();
    Ok(findings)
}

pub(super) fn scan_advisories_with_sources(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    scan_advisories_with_sources_deferred(root, opts, files, sources, false)
}

pub(super) fn scan_advisories_with_sources_deferred(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let max_chars = opts.max_chars.unwrap_or(DEFAULT_MAX_CHARS);
    let threshold = opts.advisory_chars_remaining.unwrap_or_default();
    let mut advisories: Vec<RuleFinding> = files
        .par_iter()
        .filter_map(|path| {
            let content =
                no_mistakes_rule_kernel::source_access::read_language_source(sources, path)?;
            check_advisory_content(
                path,
                root,
                max_chars,
                threshold,
                &content,
                defer_suppression,
            )
        })
        .collect();
    advisories.sort();
    Ok(advisories)
}
