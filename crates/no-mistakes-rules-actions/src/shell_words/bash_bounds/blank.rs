use std::borrow::Cow;
use std::ops::Range;
use tree_sitter::{Node, Tree};

pub(super) fn blank_in_tree(source: &str, tree: &Tree, limit: usize) -> String {
    let mut ranges = Vec::new();
    collect_closed(tree.root_node(), limit, &mut ranges);
    if ranges.is_empty() {
        return source[..limit].to_owned();
    }
    let mut bytes = source.as_bytes()[..limit].to_vec();
    for (range, is_sub) in ranges {
        let end = range.end.min(limit);
        let start = if is_sub && range.start < end {
            bytes[range.start] = b'$';
            range.start + 1
        } else {
            range.start
        };
        for byte in &mut bytes[start..end] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    }
    String::from_utf8(bytes).unwrap_or_else(|_| source[..limit].to_owned())
}

fn collect_closed(node: Node<'_>, limit: usize, out: &mut Vec<(Range<usize>, bool)>) {
    if node.start_byte() >= limit {
        return;
    }
    let kind = node.kind();
    if matches!(kind, "subshell" | "command_substitution" | "heredoc_body")
        && !node.has_error()
        && node.end_byte() <= limit
    {
        out.push((node.byte_range(), kind == "command_substitution"));
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_closed(child, limit, out);
    }
}

pub(super) fn collapse_substitutions_in_tree<'a>(source: &'a str, tree: &Tree) -> Cow<'a, str> {
    let mut ranges = Vec::new();
    collect_substitutions(tree.root_node(), &mut ranges);
    if ranges.is_empty() {
        return Cow::Borrowed(source);
    }
    ranges.sort_by_key(|range| range.start);
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0;
    for range in ranges {
        out.push_str(&source[cursor..range.start]);
        let placeholder = if source[range.clone()].starts_with('`') {
            "`...`"
        } else {
            "$(...)"
        };
        out.push_str(placeholder);
        cursor = range.end;
    }
    out.push_str(&source[cursor..]);
    Cow::Owned(out)
}

fn collect_substitutions(node: Node<'_>, out: &mut Vec<Range<usize>>) {
    if node.kind() == "command_substitution" && !node.has_error() {
        out.push(node.byte_range());
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_substitutions(child, out);
    }
}

pub(super) fn unescape_double(inner: &str, start_offset: usize) -> (String, usize) {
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
