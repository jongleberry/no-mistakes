use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use rayon::prelude::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod link_target;
pub(crate) mod parser;
use parser::InlineLink;

pub const RULE_ID: &str = "markdown-link-display-text";

const DEFAULT_EXTENSIONS: &[&str] = &[".md"];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub(crate) extensions: Vec<String>,
}

pub fn scan_with_facts(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    facts: &super::markdown_facts::MarkdownFactMap,
) -> Result<Vec<RuleFinding>> {
    let extensions = effective_extensions(opts);
    let findings: Result<Vec<Vec<RuleFinding>>> = files
        .par_iter()
        .map(|path| check_file_with_facts(root, path, &extensions, facts))
        .collect();
    let mut findings = findings?.into_iter().flatten().collect();
    no_mistakes_rule_kernel::finding::sort_findings(&mut findings);
    Ok(findings)
}

pub fn effective_extensions(opts: &Options) -> Vec<&str> {
    if opts.extensions.is_empty() {
        DEFAULT_EXTENSIONS.to_vec()
    } else {
        opts.extensions.iter().map(String::as_str).collect()
    }
}

fn check_file_with_facts(
    root: &Path,
    path: &Path,
    extensions: &[&str],
    facts: &super::markdown_facts::MarkdownFactMap,
) -> Result<Vec<RuleFinding>> {
    let rel = relative_slash_path(root, path);
    if !extensions.iter().any(|ext| rel.ends_with(ext)) {
        return Ok(Vec::new());
    }
    let markdown = facts.get_for_rule(path, RULE_ID)?;
    Ok(markdown
        .display_links
        .iter()
        .cloned()
        .filter_map(|link| link_target::finding_for_link(&rel, &markdown.source, link, extensions))
        .collect())
}

#[cfg(test)]
pub(crate) mod tests;
