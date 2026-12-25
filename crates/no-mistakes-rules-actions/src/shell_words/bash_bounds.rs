//! `tree-sitter-bash` bounds for closed subshells and individual commands.

use crate::docker_build_secrets::secret_expr::mask_github_expressions;
use std::borrow::Cow;
use std::ops::Range;
use tree_sitter::{Node, Parser};

fn parse_masked(source: &str) -> Option<tree_sitter::Tree> {
    let masked = mask_github_expressions(source)?;
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .ok()?;
    parser.parse(&masked, None)
}

/// Blanks out closed subshells, command substitutions, and heredoc bodies that
/// end before `before_byte`, preserving byte offsets and newlines.
pub fn blank_closed_subshells(source: &str, before_byte: usize) -> Cow<'_, str> {
    let limit = before_byte.min(source.len());
    let Some(tree) = parse_masked(source) else {
        return Cow::Borrowed(&source[..limit]);
    };
    let mut ranges = Vec::new();
    collect_closed(tree.root_node(), limit, &mut ranges);
    if ranges.is_empty() {
        return Cow::Borrowed(&source[..limit]);
    }
    let mut bytes = source.as_bytes()[..limit].to_vec();
    for range in ranges {
        for byte in &mut bytes[range.start..range.end.min(limit)] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    }
    Cow::Owned(String::from_utf8(bytes).unwrap_or_else(|_| source[..limit].to_owned()))
}

fn collect_closed(node: Node<'_>, limit: usize, out: &mut Vec<Range<usize>>) {
    if node.start_byte() >= limit {
        return;
    }
    if matches!(
        node.kind(),
        "subshell" | "command_substitution" | "heredoc_body"
    ) && !node.has_error()
        && node.end_byte() <= limit
    {
        out.push(node.byte_range());
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_closed(child, limit, out);
    }
}

/// The command text starting at `command_start`, bounded before the delimiter
/// closing any enclosing subshell, substitution, backtick, or quoted script.
pub fn command_slice(source: &str, command_start: usize) -> Cow<'_, str> {
    slice_at(source, command_start.min(source.len()), 0)
}

fn slice_at(source: &str, command_start: usize, depth: usize) -> Cow<'_, str> {
    if depth >= 8 || command_start >= source.len() {
        return Cow::Borrowed(source.get(command_start..).unwrap_or(""));
    }
    let Some(tree) = parse_masked(source) else {
        return line_fallback(source, command_start);
    };
    let Some(node) = deepest_enclosing(tree.root_node(), command_start) else {
        return line_fallback(source, command_start);
    };
    match node.kind() {
        "command" => {
            let end = node
                .parent()
                .filter(|parent| {
                    parent.kind() == "redirected_statement"
                        && parent.child_by_field_name("body") == Some(node)
                        && !parent.has_error()
                })
                .map_or(node.end_byte(), |parent| parent.end_byte());
            Cow::Borrowed(&source[command_start..end.min(source.len())])
        }
        "raw_string" => {
            let inner_start = node.start_byte() + 1;
            let raw = &source[node.byte_range()];
            let inner_end = node.end_byte() - usize::from(raw.len() > 1 && raw.ends_with('\''));
            let Some(rel) = command_start
                .checked_sub(inner_start)
                .filter(|rel| inner_start + *rel < inner_end)
            else {
                return line_fallback(source, command_start);
            };
            slice_at(&source[inner_start..inner_end], rel, depth + 1)
        }
        "string" => {
            let inner_start = node.start_byte() + 1;
            let raw = &source[node.byte_range()];
            let inner_end = node.end_byte() - usize::from(raw.len() > 1 && raw.ends_with('"'));
            if command_start < inner_start || command_start >= inner_end {
                return line_fallback(source, command_start);
            }
            let (unescaped, mapped) =
                unescape_double(&source[inner_start..inner_end], command_start - inner_start);
            if mapped >= unescaped.len() {
                return Cow::Owned(String::new());
            }
            Cow::Owned(slice_at(&unescaped, mapped, depth + 1).into_owned())
        }
        _ => line_fallback(source, command_start),
    }
}

fn deepest_enclosing(node: Node<'_>, at: usize) -> Option<Node<'_>> {
    if node.start_byte() > at || node.end_byte() <= at {
        return None;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if let Some(found) = deepest_enclosing(child, at) {
            return Some(found);
        }
    }
    (matches!(node.kind(), "command" | "raw_string" | "string") && !node.has_error())
        .then_some(node)
}

fn line_fallback(source: &str, start: usize) -> Cow<'_, str> {
    let tail = source.get(start..).unwrap_or("");
    let end = tail.find('\n').unwrap_or(tail.len());
    Cow::Borrowed(&tail[..end])
}

fn unescape_double(inner: &str, start_offset: usize) -> (String, usize) {
    let mut out = String::with_capacity(inner.len());
    let mut mapped = None;
    let mut chars = inner.char_indices().peekable();
    while let Some((rel, ch)) = chars.next() {
        if mapped.is_none() && rel >= start_offset {
            mapped = Some(out.len());
        }
        if ch == '\\' {
            if let Some((_, next)) = chars.next() {
                if next == '\n' {
                    continue;
                }
                if !matches!(next, '"' | '\\' | '$' | '`') {
                    out.push('\\');
                }
                out.push(next);
                continue;
            }
        }
        out.push(ch);
    }
    let mapped = mapped.unwrap_or(out.len());
    (out, mapped)
}
