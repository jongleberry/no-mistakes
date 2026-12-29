use super::{RustWork, RUST_MAX_LINES_PER_FILE, RUST_NO_INLINE_ALLOWS, RUST_NO_INLINE_TESTS};
use no_mistakes_core::codebase::rules::{
    source_access, suppress_rule_findings_for_path, suppress_rule_findings_with_source,
};
use no_mistakes_core::codebase::ts_source::{has_disable_file_comment, SourceStore};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::rust_source::{evaluate, RustSourceChecks};
use std::path::Path;

pub(crate) fn scan_file_outputs(
    root: &Path,
    path: &Path,
    work: &RustWork,
    sources: &SourceStore,
    defer_suppression: bool,
    parse: impl FnOnce(&str) -> syn::Result<syn::File>,
) -> Vec<(Option<usize>, RuleFinding)> {
    let content = match sources.read_path(path) {
        Ok(content) => content,
        Err(error) => {
            let make = |rule| source_access::read_failure(root, path, rule, &error);
            let mut findings: Vec<_> = work
                .max_limits
                .iter()
                .map(|limit| (Some(*limit), make(RUST_MAX_LINES_PER_FILE)))
                .collect();
            if work.inline_tests {
                findings.push((None, make(RUST_NO_INLINE_TESTS)));
            }
            if work.inline_allows {
                findings.push((None, make(RUST_NO_INLINE_ALLOWS)));
            }
            if !defer_suppression {
                findings.retain(|(_, finding)| {
                    let mut candidate = vec![finding.clone()];
                    suppress_rule_findings_for_path(sources, path, &mut candidate);
                    !candidate.is_empty()
                });
            }
            return findings;
        }
    };
    scan_outputs_with_parser(
        root,
        path,
        work,
        &content,
        Some(sources),
        defer_suppression,
        parse,
    )
}

pub(crate) fn scan_outputs_with_parser(
    root: &Path,
    path: &Path,
    work: &RustWork,
    content: &str,
    sources: Option<&SourceStore>,
    defer_suppression: bool,
    parse: impl FnOnce(&str) -> syn::Result<syn::File>,
) -> Vec<(Option<usize>, RuleFinding)> {
    let max_limits = if work.max_limits.is_empty()
        || defer_suppression
        || !has_disable_file_comment(content, RUST_MAX_LINES_PER_FILE)
    {
        &work.max_limits[..]
    } else {
        &[]
    };
    let checks = RustSourceChecks {
        max_limits,
        inline_tests: work.inline_tests
            && (defer_suppression || !has_disable_file_comment(content, RUST_NO_INLINE_TESTS)),
        inline_allows: work.inline_allows
            && (defer_suppression || !has_disable_file_comment(content, RUST_NO_INLINE_ALLOWS)),
    };
    let findings = evaluate(root, path, content, checks, parse);
    let mut findings: Vec<_> = findings
        .into_iter()
        .filter(|(_, finding)| {
            defer_suppression || {
                let mut candidate = vec![finding.clone()];
                match sources {
                    Some(sources) => {
                        suppress_rule_findings_for_path(sources, path, &mut candidate);
                    }
                    None => {
                        suppress_rule_findings_with_source(&mut candidate, content);
                    }
                }
                !candidate.is_empty()
            }
        })
        .collect();
    findings.sort();
    findings.dedup();
    findings
}
