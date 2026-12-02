use crate::codebase::ts_source::relative_slash_path;
use crate::codebase::yaml_document::Document;
use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::finding::RuleFinding;
use regex::Regex;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod execution;
mod yaml_images;
mod yaml_uses;
#[doc(hidden)]
pub use execution::diagnostics_with_files_and_sources;

pub const RULE_ID: &str = "github-actions-pinned-hash";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) exclude_paths: Vec<String>,
    pub(crate) images: bool,
}

super::borrowed_source_rule_entrypoints!();

pub fn check(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

pub(crate) use execution::check_with_files_sources_and_deferred_suppression;

pub(crate) fn build_exclude_globset(patterns: &[String]) -> GlobSet {
    let mut builder = GlobSetBuilder::new();
    for pat in patterns {
        if let Ok(glob) = Glob::new(pat) {
            builder.add(glob);
        }
    }
    builder.build().unwrap_or_else(|_| GlobSet::empty())
}

pub(crate) fn build_patterns() -> (Regex, Regex, Regex) {
    (
        Regex::new(r"^\s*-?\s*uses:\s+(\S+)(.*)$").expect("uses pattern"),
        Regex::new(r"^[0-9a-fA-F]{40}$").expect("sha pattern"),
        // Allow `# v1`, `# v1.2`, `# v1.2.3`, `# 1.87.0`, `# v1.0.0-beta+build.1`
        Regex::new(r"^#\s*v?\d+(?:\.\d+)*(?:[-+][\w.+-]+)?\s*$").expect("version comment pattern"),
    )
}

fn check_file_with_sources(
    path: &Path,
    root: &Path,
    exclude_set: &GlobSet,
    patterns: (&Regex, &Regex, &Regex),
    images: bool,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Vec<RuleFinding> {
    let rel = relative_slash_path(root, path);
    if exclude_set.is_match(rel.as_str()) {
        return Vec::new();
    }
    let ext = path.extension().and_then(|extension| extension.to_str());
    if !matches!(ext, Some("yml" | "yaml"))
        || (!rel.starts_with(".github/workflows/")
            && !(rel.starts_with(".github/actions/")
                && (rel.ends_with("/action.yml") || rel.ends_with("/action.yaml"))))
    {
        return Vec::new();
    }
    let content = match super::source_access::checked_source(sources, path, root, RULE_ID) {
        Ok(source) => source,
        Err(finding) => return vec![*finding],
    };
    check_source(path, root, patterns, images, &content, sources)
}

fn check_source(
    path: &Path,
    root: &Path,
    patterns: (&Regex, &Regex, &Regex),
    images: bool,
    content: &str,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Vec<RuleFinding> {
    let (uses_re, sha_re, version_re) = patterns;
    let file = relative_slash_path(root, path);
    let mut findings = Vec::new();

    match sources.parse_yaml_documents_path(path) {
        Ok(_) => {
            let (doc, incomplete_line) = Document::parse_with_comments(content);
            yaml_uses::append_uses(&doc, content, &file, sha_re, version_re, &mut findings);
            if images {
                yaml_images::append_images(&doc, &file, &mut findings);
            }
            if let Some(line) = incomplete_line {
                append_malformed_uses(
                    content,
                    &file,
                    uses_re,
                    sha_re,
                    version_re,
                    line,
                    &mut findings,
                );
                findings.push(super::source_access::unanalyzable_source(
                    root,
                    path,
                    RULE_ID,
                    "cannot parse YAML with comment locations".to_string(),
                ));
            }
        }
        Err(error) => {
            append_malformed_uses(
                content,
                &file,
                uses_re,
                sha_re,
                version_re,
                1,
                &mut findings,
            );
            findings.push(super::source_access::unanalyzable_source(
                root,
                path,
                RULE_ID,
                format!("cannot parse YAML: {error}"),
            ));
        }
    }
    findings.sort_by(|left, right| {
        left.line
            .cmp(&right.line)
            .then(left.message.cmp(&right.message))
    });
    findings
}

// Fallback when YAML fails to parse: keep simple `uses:` findings alongside the unanalyzable diagnostic.
fn append_malformed_uses(
    content: &str,
    file: &str,
    uses_re: &Regex,
    sha_re: &Regex,
    version_re: &Regex,
    first_line: usize,
    findings: &mut Vec<RuleFinding>,
) {
    for (i, line) in content
        .lines()
        .enumerate()
        .skip(first_line.saturating_sub(1))
    {
        let Some(caps) = uses_re.captures(line) else {
            continue;
        };
        let raw = caps.get(1).map_or("", |m| m.as_str());
        let uses_value = raw
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            .unwrap_or(raw);
        if yaml_uses::exempt(uses_value) {
            continue;
        }
        let trailing = caps.get(2).map_or("", |m| m.as_str()).trim();
        if let Some(finding) =
            yaml_uses::unpinned_finding(file, i + 1, uses_value, sha_re, version_re, trailing)
        {
            findings.push(finding);
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
