use super::{disable_directives, NamedDisableDirective};
use crate::codebase::rules::test_no_duplicate_bodies;
use std::path::Path;

#[path = "host_tree_comments.rs"]
mod host_tree_comments;
#[path = "rust_docs.rs"]
mod rust_docs;
#[path = "rust_scan.rs"]
mod rust_scan;
use host_tree_comments::host_comments;

/// Audit only comments in the host language, never documentation examples or literals.
pub(crate) fn audit_directives_for_path(
    source: &str,
    path: &Path,
    javascript: Option<&str>,
) -> Vec<(NamedDisableDirective, bool)> {
    if !source.contains("no-mistakes-disable-") {
        return Vec::new();
    }
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    if ["md", "markdown", "mdx"]
        .iter()
        .any(|ext| extension.eq_ignore_ascii_case(ext))
    {
        return ordinary(disable_directives(&markdown_comments(source), false));
    }
    if extension.eq_ignore_ascii_case("rs") {
        return rust_scan::directives(source);
    }
    let host = if extension.eq_ignore_ascii_case("rb") {
        Some(tree_sitter_ruby::LANGUAGE.into())
    } else if extension.eq_ignore_ascii_case("sh") || extension.eq_ignore_ascii_case("bash") {
        Some(tree_sitter_bash::LANGUAGE.into())
    } else {
        None
    };
    if let Some(comments) = host.and_then(|language| host_comments(source, &language)) {
        return ordinary(disable_directives(&comments, false));
    }
    let mut directives = disable_directives(source, true);
    if let Some(javascript) = javascript {
        directives.retain(|item| item.rule != test_no_duplicate_bodies::RULE_ID);
        directives.extend(
            disable_directives(javascript, true)
                .into_iter()
                .filter(|item| item.rule == test_no_duplicate_bodies::RULE_ID),
        );
    }
    ordinary(directives)
}
fn ordinary(items: Vec<NamedDisableDirective>) -> Vec<(NamedDisableDirective, bool)> {
    items.into_iter().map(|item| (item, false)).collect()
}
fn mask(bytes: &mut [u8]) {
    // The directive grammar treats a leading BOM as an invisible header prefix.
    let start = if bytes.starts_with(b"\xef\xbb\xbf") {
        3
    } else {
        0
    };
    for byte in &mut bytes[start..] {
        if !matches!(*byte, b'\n' | b'\r' | b' ' | b'\t') {
            *byte = b'x';
        }
    }
}

fn markdown_comments(source: &str) -> String {
    use pulldown_cmark::{Event, Options, Parser};
    let mut output = source.as_bytes().to_vec();
    mask(&mut output);
    // Offset events exclude fenced, indented, and inline code even inside lists
    // and blockquotes, while keeping the original physical directive locations.
    for (event, range) in Parser::new_ext(source, Options::all()).into_offset_iter() {
        if !matches!(event, Event::Html(_) | Event::InlineHtml(_)) {
            continue;
        }
        let html = &source[range.clone()];
        let mut cursor = 0;
        while let Some(start) = html[cursor..].find("<!--") {
            let start = cursor + start;
            let end = html[start..]
                .find("-->")
                .map_or(html.len(), |end| start + end + 3);
            output[range.start + start..range.start + end]
                .copy_from_slice(&html.as_bytes()[start..end]);
            cursor = end;
        }
    }
    String::from_utf8(output).expect("mask preserves UTF-8")
}
