use no_mistakes_rule_kernel::source_access::RuleSources;
use std::collections::BTreeSet;
use std::path::Path;

mod csharp;
mod rust;
mod swift;
mod tree;
mod typescript;

#[derive(Clone, Copy)]
enum Language {
    Rust,
    TypeScriptOrJs,
    CSharp,
    Swift,
}

pub fn first_executable_changed_line<S: RuleSources>(
    root: &Path,
    file: &str,
    added: &BTreeSet<u32>,
    fallback_line: u32,
    sources: &S,
) -> Option<u32> {
    let path = no_mistakes_invocation::RepoPath::resolve_os_path(root, file);
    let Some(language) = language_for_path(&path) else {
        return Some(fallback_line);
    };
    // Returning `fallback_line` fails closed and emits the coverage-patch unanalyzable finding.
    // ast-grep-ignore: no-discarded-source-read
    let Ok(source) = sources.read_source_path(&path) else {
        return Some(fallback_line);
    };
    let found = match language {
        Language::Rust => rust::first_executable_line(&source, added),
        Language::TypeScriptOrJs => typescript::first_executable_line(&path, source, added),
        Language::CSharp => csharp::first_executable_line(&source, added),
        Language::Swift => {
            let top_level_code = path.file_name().is_some_and(|name| name == "main.swift");
            swift::first_executable_line(&source, added, top_level_code)
        }
    };
    found.unwrap_or(Some(fallback_line))
}

fn language_for_path(path: &Path) -> Option<Language> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("rs") => Some(Language::Rust),
        Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs") => {
            Some(Language::TypeScriptOrJs)
        }
        Some("cs") => Some(Language::CSharp),
        Some("swift") => Some(Language::Swift),
        _ => None,
    }
}

pub(super) fn overlaps(spans: &[(u32, u32)], line: u32) -> bool {
    spans
        .iter()
        .any(|&(start, end)| line >= start && line <= end)
}

pub(super) fn line_starts(source: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(memchr::memchr_iter(b'\n', source.as_bytes()).map(|idx| idx + 1))
        .collect()
}

pub(super) fn span_lines(line_starts: &[usize], span: oxc_span::Span) -> (u32, u32) {
    let start = line_starts.partition_point(|&offset| offset <= span.start as usize) as u32;
    let last = span.end.saturating_sub(1).max(span.start) as usize;
    let end = line_starts.partition_point(|&offset| offset <= last) as u32;
    (start, end)
}

pub(super) fn line_has_code(
    source: &str,
    line_starts: &[usize],
    comment_ranges: &[(usize, usize)],
    line: u32,
) -> bool {
    let idx = (line - 1) as usize;
    let line_start = line_starts[idx];
    let line_end = line_starts.get(idx + 1).copied().unwrap_or(source.len());
    let first_comment = comment_ranges.partition_point(|&(_, end)| end <= line_start);
    let mut cursor = line_start;
    for &(comment_start, comment_end) in &comment_ranges[first_comment..] {
        if comment_start >= line_end {
            break;
        }
        if comment_start > cursor && !source[cursor..comment_start].trim().is_empty() {
            return true;
        }
        cursor = comment_end.min(line_end);
    }
    !source[cursor..line_end].trim().is_empty()
}

#[cfg(test)]
mod csharp_edge_tests;
#[cfg(test)]
mod csharp_tests;
#[cfg(test)]
mod swift_tests;
#[cfg(test)]
mod tests;
