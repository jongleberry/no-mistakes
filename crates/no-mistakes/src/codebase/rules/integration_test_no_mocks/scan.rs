use super::{compile_options, strings, strip, CompiledOptions, Options, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::ts_source::{byte_offset_to_line, relative_slash_path, SourceStore};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use regex::Regex;
use std::path::{Path, PathBuf};

pub(super) fn scan_with_sources(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    facts: &dyn crate::codebase::dependencies::graph::TsFactLookup,
) -> Result<Vec<RuleFinding>> {
    let compiled = compile_options(opts)?;
    let mut findings: Vec<RuleFinding> = files
        .par_iter()
        .flat_map(|path| {
            check_file_with_sources(
                root,
                path,
                &compiled,
                sources,
                session,
                facts.get_ts_facts(path),
            )
        })
        .collect();
    super::super::sort_findings(&mut findings);
    Ok(findings)
}

pub(super) fn check_file_with_sources(
    root: &Path,
    path: &Path,
    compiled: &CompiledOptions,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    facts: Option<&TsFileFacts>,
) -> Vec<RuleFinding> {
    let content = match super::super::source_access::read_selected_source(
        root, path, RULE_ID, sources, session,
    ) {
        Ok(content) => content,
        Err(finding) => return vec![*finding],
    };
    let rel = relative_slash_path(root, path);
    let mut findings = Vec::new();
    // Unsupported files and failed parses retain the textual fallback.
    let parsed = facts.filter(|ts| {
        crate::codebase::dependencies::extract::is_indexable(path) && ts.parse_error.is_none()
    });
    if let Some(ts) = parsed {
        let calls = ts
            .namespaces
            .literal_import_spans
            .iter()
            .filter(|(_, _, kind)| *kind == ImportKind::Require)
            .map(|(offset, specifier, _)| {
                (
                    specifier.as_str(),
                    byte_offset_to_line(&content, *offset as usize) as usize,
                )
            });
        let assignments = ts
            .namespaces
            .import_equals
            .iter()
            .filter(|import| import.kind == ImportKind::Require)
            .map(|import| (import.specifier.as_str(), import.line as usize));
        for (specifier, line) in calls.chain(assignments) {
            for (label, _) in &compiled.modules {
                if specifier == label
                    || specifier
                        .strip_prefix(label.as_str())
                        .is_some_and(|suffix| suffix.starts_with('/'))
                {
                    findings.push(finding(&rel, label, line));
                }
            }
        }
    }
    let comments_removed = strip::comments_and_regex_literals(&content);
    findings.extend(module_findings(
        &rel,
        &comments_removed,
        &compiled.modules,
        parsed.is_some(),
    ));
    findings.sort_by_key(|finding| finding.line);
    findings
}

fn module_findings(
    rel: &str,
    comments_removed: &str,
    modules: &[(String, Regex)],
    parsed_requires: bool,
) -> Vec<RuleFinding> {
    modules
        .iter()
        .flat_map(|(label, regex)| {
            regex
                .find_iter(comments_removed)
                .filter(|matched| {
                    !(parsed_requires && matched.as_str().starts_with("require"))
                        && !strings::is_inside_string(comments_removed.as_bytes(), matched.start())
                })
                .map(|matched| {
                    finding(
                        rel,
                        label,
                        byte_offset_to_line(comments_removed, matched.start()) as usize,
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn finding(rel: &str, label: &str, line: usize) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel.to_string(),
        line,
        message: format!(
            "{rel}: integration tests must not use mocking libraries (`{label}`); use real dependencies and test helpers instead"
        ),
        import: Some(label.to_string()),
        target: None,
        uncovered_lines: Vec::new(),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
