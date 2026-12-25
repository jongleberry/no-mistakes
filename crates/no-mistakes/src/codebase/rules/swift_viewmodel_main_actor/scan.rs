use super::{CompiledOptions, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::swift_viewmodel_main_actor::{evaluate, ClassDeclaration};
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static CLASS_DECL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bclass\s+([A-Za-z_][A-Za-z0-9_]*)\b").expect("class pattern"));

const MODIFIERS: &[&str] = &[
    "public",
    "private",
    "internal",
    "open",
    "fileprivate",
    "final",
    "dynamic",
    "isolated",
    "nonisolated",
    "indirect",
    "distributed",
    "package",
];

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    super::super::masked_source::scan_masked_files_checked(
        root,
        opts,
        files,
        sources,
        session,
        defer_suppression,
        check_file,
    )
}

fn check_file(
    root: &Path,
    path: &Path,
    opts: &CompiledOptions,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    super::super::masked_source::scan_masked_file_checked(
        super::super::MaskedFileContext::new(
            root,
            path,
            RULE_ID,
            &opts.allow,
            sources,
            defer_suppression,
        ),
        session,
        super::super::lexical_mask::swift_code_mask,
        |source, code, rel| {
            let classes = CLASS_DECL.captures_iter(code).filter_map(|cap| {
                let name = cap.get(1)?;
                // Avoid rescanning the source prefix and attributes for unrelated classes.
                if !name.as_str().ends_with(&opts.suffix) {
                    return None;
                }
                let start = cap.get(0).map_or(name.start(), |m| m.start());
                let line = source[..start].bytes().filter(|&b| b == b'\n').count() + 1;
                Some(ClassDeclaration {
                    name: name.as_str(),
                    line,
                    attributes: attributes(code, start),
                })
            });
            evaluate(rel, classes, &opts.suffix, &opts.attribute, &opts.message)
        },
    )
}

fn attributes(source: &str, mut i: usize) -> Vec<&str> {
    let bytes = source.as_bytes();
    let mut attributes = Vec::new();
    loop {
        i = skip_ws(bytes, i);
        if i == 0 {
            break;
        }
        let has_arguments = bytes[i - 1] == b')';
        if has_arguments {
            let Some(open) = matching_open_paren(bytes, i) else {
                break;
            };
            i = skip_ws(bytes, open);
        }
        let Some((ident, start)) = ident_ending_at(source, i) else {
            break;
        };
        if start > 0 && bytes[start - 1] == b'@' {
            attributes.push(ident);
            i = start - 1;
        } else if !has_arguments && MODIFIERS.contains(&ident) {
            i = start;
        } else {
            break;
        }
    }
    attributes
}

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
    while i > 0 && matches!(bytes[i - 1], b' ' | b'\t' | b'\n' | b'\r') {
        i -= 1;
    }
    i
}

fn matching_open_paren(bytes: &[u8], mut i: usize) -> Option<usize> {
    let mut depth = 0;
    while i > 0 {
        i -= 1;
        match bytes[i] {
            b')' => depth += 1,
            b'(' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

fn ident_ending_at(source: &str, end: usize) -> Option<(&str, usize)> {
    let bytes = source.as_bytes();
    if end == 0 || !is_ident(bytes[end - 1]) {
        return None;
    }
    let mut start = end - 1;
    while start > 0 && is_ident(bytes[start - 1]) {
        start -= 1;
    }
    Some((&source[start..end], start))
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}
