use crate::yaml_document::Document;
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::unanalyzable_source;
use regex::Regex;
use serde::Deserialize;
use std::path::Path;

mod fallback;
mod yaml_images;
pub(crate) mod yaml_uses;

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_PINNED_HASH as RULE_ID;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub exclude_paths: Vec<String>,
    pub images: bool,
}

pub fn build_exclude_globset(patterns: &[String]) -> GlobSet {
    let mut builder = GlobSetBuilder::new();
    for pat in patterns {
        if let Ok(glob) = Glob::new(pat) {
            builder.add(glob);
        }
    }
    builder.build().unwrap_or_else(|_| GlobSet::empty())
}

pub fn build_patterns() -> (Regex, Regex, Regex) {
    (
        Regex::new(r"^\s*-?\s*uses:\s+(\S+)(.*)$").expect("uses pattern"),
        Regex::new(r"^[0-9a-fA-F]{40}$").expect("sha pattern"),
        // Allow `# v1`, `# v1.2`, `# v1.2.3`, `# 1.87.0`, `# v1.0.0-beta+build.1`
        Regex::new(r"^#\s*v?\d+(?:\.\d+)*(?:[-+][\w.+-]+)?\s*$").expect("version comment pattern"),
    )
}

pub struct ParsedYamlCheck<'a> {
    pub path: &'a Path,
    pub root: &'a Path,
    pub file: &'a str,
    pub doc: &'a Document,
    pub incomplete_line: Option<usize>,
    pub recovery: Option<&'a Document>,
    pub content: &'a str,
    pub patterns: (&'a Regex, &'a Regex, &'a Regex),
    pub images: bool,
}

pub fn check_parsed_yaml(input: ParsedYamlCheck<'_>) -> Vec<RuleFinding> {
    let ParsedYamlCheck {
        path,
        root,
        file,
        doc,
        incomplete_line,
        recovery,
        content,
        patterns,
        images,
    } = input;
    let (uses_re, sha_re, version_re) = patterns;
    let mut findings = Vec::new();
    yaml_uses::append_uses(doc, content, file, sha_re, version_re, &mut findings);
    if images {
        yaml_images::append_images(doc, file, &mut findings);
    }
    if let Some(line) = incomplete_line {
        if let Some(comment_free) = recovery {
            let start_root = doc.roots().len();
            yaml_uses::append_uses_from_comment_free(
                comment_free,
                start_root,
                content,
                file,
                sha_re,
                version_re,
                &mut findings,
            );
            if images {
                yaml_images::append_images_from_root(comment_free, start_root, file, &mut findings);
            }
        } else {
            fallback::append_malformed_uses(
                content,
                file,
                uses_re,
                sha_re,
                version_re,
                line,
                &mut findings,
            );
        }
        findings.push(unanalyzable_source(
            root,
            path,
            RULE_ID,
            "cannot parse YAML with comment locations".to_string(),
        ));
    }
    sort_findings(&mut findings);
    findings
}

pub fn check_malformed_yaml(
    path: &Path,
    root: &Path,
    file: &str,
    content: &str,
    patterns: (&Regex, &Regex, &Regex),
    error: &str,
) -> Vec<RuleFinding> {
    let (uses_re, sha_re, version_re) = patterns;
    let mut findings = Vec::new();
    fallback::append_malformed_uses(content, file, uses_re, sha_re, version_re, 1, &mut findings);
    findings.push(unanalyzable_source(
        root,
        path,
        RULE_ID,
        format!("cannot parse YAML: {error}"),
    ));
    sort_findings(&mut findings);
    findings
}

fn sort_findings(findings: &mut [RuleFinding]) {
    findings.sort_by(|left, right| {
        left.line
            .cmp(&right.line)
            .then(left.message.cmp(&right.message))
    });
}

#[cfg(test)]
mod tests;
