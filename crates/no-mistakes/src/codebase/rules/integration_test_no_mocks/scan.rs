use super::{compile_options, strings, strip, CompiledOptions, Options, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::ts_source::{byte_offset_to_line, relative_slash_path, SourceStore};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use regex::Regex;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

struct RequireEvidence<'a> {
    parsed: bool,
    non_loader: &'a [u32],
    proven_loader: &'a [u32],
    literal_offsets: HashSet<u32>,
}

impl<'a> RequireEvidence<'a> {
    fn from_facts(parsed: Option<&'a TsFileFacts>) -> Self {
        let Some(ts) = parsed else {
            return Self {
                parsed: false,
                non_loader: &[],
                proven_loader: &[],
                literal_offsets: HashSet::new(),
            };
        };
        let literal_offsets = ts
            .namespaces
            .literal_import_spans
            .iter()
            .filter(|(_, _, k)| *k == ImportKind::Require)
            .map(|(o, _, _)| *o)
            .collect();
        Self {
            parsed: true,
            non_loader: &ts.namespaces.non_loader_require_offsets,
            proven_loader: &ts.namespaces.proven_loader_require_offsets,
            literal_offsets,
        }
    }
}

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
    // Unsupported files and failed parses retain the textual fallback.
    let parsed = facts.filter(|ts| {
        crate::codebase::dependencies::extract::is_indexable(path) && ts.parse_error.is_none()
    });
    let evidence = RequireEvidence::from_facts(parsed);
    let comments_removed = strip::comments_and_regex_literals(&content);
    let (mut findings, emitted) =
        module_findings(&rel, &comments_removed, &compiled.modules, &evidence);
    if let Some(ts) = parsed {
        for (offset, specifier, _) in ts
            .namespaces
            .literal_import_spans
            .iter()
            .filter(|(_, _, kind)| *kind == ImportKind::Require)
        {
            let line = byte_offset_to_line(&content, *offset as usize) as usize;
            for (label, _) in &compiled.modules {
                if matches_module(specifier, label) && !emitted.contains(&(*offset, label.as_str()))
                {
                    findings.push(finding(&rel, label, line, false));
                }
            }
        }
        for import in ts
            .namespaces
            .import_equals
            .iter()
            .filter(|import| import.kind == ImportKind::Require)
        {
            let line = import.line as usize;
            for (label, _) in &compiled.modules {
                if matches_module(&import.specifier, label)
                    && !findings
                        .iter()
                        .any(|i| i.line == line && i.target.is_none() && i.import.as_deref() == Some(label))
                {
                    findings.push(finding(&rel, label, line, false));
                }
            }
        }
        let emitted_offsets: HashSet<u32> = emitted.iter().map(|(o, _)| *o).collect();
        super::dynamic_require::append_findings(
            &rel, &content, ts, &compiled.modules, &emitted_offsets, &mut findings,
        );
    }
    findings.sort_by(|a, b| a.line.cmp(&b.line).then_with(|| a.import.cmp(&b.import)));
    findings
}

pub(super) fn matches_module(specifier: &str, label: &str) -> bool {
    specifier == label
        || specifier
            .strip_prefix(label)
            .is_some_and(|suffix| suffix.starts_with('/'))
}

fn module_findings<'a>(
    rel: &str,
    comments_removed: &str,
    modules: &'a [(String, Regex)],
    evidence: &RequireEvidence<'_>,
) -> (Vec<RuleFinding>, HashSet<(u32, &'a str)>) {
    let mut findings = Vec::new();
    let mut emitted = HashSet::new();
    for (label, regex) in modules {
        for matched in regex.find_iter(comments_removed) {
            if strings::is_inside_string(comments_removed.as_bytes(), matched.start()) {
                continue;
            }
            let content_offset = comments_removed[..matched.start()].chars().count() as u32;
            let line = byte_offset_to_line(comments_removed, matched.start()) as usize;
            let mut unanalyzable = false;
            if matched.as_str().starts_with("require") {
                let inside_ident = comments_removed[..matched.start()]
                    .chars()
                    .next_back()
                    .is_some_and(|ch| matches!(ch, '$' | '#' | '_') || ch.is_alphanumeric());
                if inside_ident || evidence.non_loader.binary_search(&content_offset).is_ok() {
                    continue;
                }
                let proven = !evidence.parsed
                    || evidence.proven_loader.binary_search(&content_offset).is_ok()
                    || evidence.literal_offsets.contains(&content_offset);
                unanalyzable = !proven;
            }
            emitted.insert((content_offset, label.as_str()));
            findings.push(finding(rel, label, line, unanalyzable));
        }
    }
    (findings, emitted)
}

fn finding(rel: &str, label: &str, line: usize, unanalyzable: bool) -> RuleFinding {
    let message = if unanalyzable {
        format!("{rel}: cannot statically determine whether `require` loads mocking library `{label}`; use a proven local helper, import a real dependency, or configure `options.unanalyzable`")
    } else {
        format!("{rel}: integration tests must not use mocking libraries (`{label}`); use real dependencies and test helpers instead")
    };
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel.to_string(),
        line,
        message,
        import: Some(label.to_string()),
        target: unanalyzable.then(|| "unanalyzable".to_string()),
        uncovered_lines: Vec::new(),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
