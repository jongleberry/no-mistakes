use super::{strings, strip, CompiledOptions, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::extract::{
    extract_import_facts_from_program_with_source, ImportKind,
};
use crate::codebase::ts_source::{byte_offset_to_line, relative_slash_path, SourceStore};
use no_mistakes_rule_kernel::finding::RuleFinding;
use regex::Regex;
use std::path::Path;

pub(super) fn check_file_with_sources(
    root: &Path,
    path: &Path,
    compiled: &CompiledOptions,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Vec<RuleFinding> {
    let content = match super::super::source_access::read_selected_source(
        root, path, RULE_ID, sources, session,
    ) {
        Ok(content) => content,
        Err(finding) => return vec![*finding],
    };
    let rel = relative_slash_path(root, path);
    let mut findings = Vec::new();
    let mut parsed_requires = false;
    if content.contains("require") {
        let analyze = |program: &oxc_ast::ast::Program<'_>, source: &str| {
            extract_import_facts_from_program_with_source(program, source)
                .namespaces
                .literal_import_spans
        };
        let loads = match session {
            Some(session) => session.with_program(path, &content, analyze),
            None => crate::ast::with_program(path, &content, analyze),
        };
        // Retain the textual fallback for unsupported files and parse failures.
        if let Ok(loads) = loads {
            parsed_requires = true;
            for (offset, specifier, kind) in loads {
                if kind != ImportKind::Require {
                    continue;
                }
                for (label, _) in &compiled.modules {
                    if specifier == *label
                        || specifier
                            .strip_prefix(label.as_str())
                            .is_some_and(|suffix| suffix.starts_with('/'))
                    {
                        findings.push(finding(
                            &rel,
                            label,
                            byte_offset_to_line(&content, offset as usize) as usize,
                        ));
                    }
                }
            }
        }
    }
    let comments_removed = strip::comments_and_regex_literals(&content);
    findings.extend(module_findings(
        &rel,
        &comments_removed,
        &compiled.modules,
        parsed_requires,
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
