use super::super::literal_sql::{unescape_c_style, LiteralSql};
use no_mistakes_ts_analysis::text::line_number;
use tree_sitter::Node;

pub(super) fn extract_literal(node: Node<'_>, source: &str) -> Option<LiteralSql> {
    let node = unwrap_parens(node);
    match node.kind() {
        "line_string_literal" => extract_line_string(node, source),
        "multi_line_string_literal" => extract_multiline_string(node, source),
        "raw_string_literal" => {
            let raw = source.get(node.byte_range())?;
            let hashes = raw.bytes().take_while(|byte| *byte == b'#').count();
            let body = raw.get(hashes..raw.len().checked_sub(hashes)?)?;
            if body.starts_with("\"\"\"") {
                extract_multiline_string(node, source)
            } else {
                extract_line_string(node, source)
            }
        }
        _ => None,
    }
}

pub(super) fn unwrap_parens(mut node: Node<'_>) -> Node<'_> {
    while node.kind() == "parenthesized_expression" {
        let Some(inner) = node.named_child(0) else {
            break;
        };
        node = inner;
    }
    node
}

fn has_interpolation(node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .any(|child| child.kind() == "interpolated_expression");
    found
}

fn extract_line_string(node: Node<'_>, source: &str) -> Option<LiteralSql> {
    if has_interpolation(node) {
        return None;
    }
    let raw = source.get(node.byte_range())?;
    let hashes = raw.bytes().take_while(|byte| *byte == b'#').count();
    let trimmed = raw
        .get(hashes..raw.len().checked_sub(hashes)?)?
        .strip_prefix('"')?
        .strip_suffix('"')?;
    if trimmed.contains('\n') {
        return None;
    }
    let text = decode(trimmed, hashes)?;
    let mut sql = LiteralSql::new();
    let line = line_number(source, node.start_byte() as u32) as u32;
    sql.append(&text, line, false);
    Some(sql)
}

fn extract_multiline_string(node: Node<'_>, source: &str) -> Option<LiteralSql> {
    if has_interpolation(node) {
        return None;
    }
    let raw = source.get(node.byte_range())?;
    let hashes = raw.bytes().take_while(|byte| *byte == b'#').count();
    let inner = raw
        .get(hashes..raw.len().checked_sub(hashes)?)?
        .strip_prefix("\"\"\"")?
        .strip_suffix("\"\"\"")?;
    let after_open = inner
        .strip_prefix("\r\n")
        .or_else(|| inner.strip_prefix('\n'))?;
    let last_nl = after_open.rfind('\n')?;
    let indent = &after_open[last_nl + 1..];
    if !indent.chars().all(|ch| ch == ' ' || ch == '\t') {
        return None;
    }
    let body = after_open[..last_nl].trim_end_matches('\r');
    let start_line = line_number(source, node.start_byte() as u32) as u32;
    let mut sql = LiteralSql::new();
    let mut lines = body.split('\n').enumerate().peekable();
    while let Some((idx, line)) = lines.next() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let stripped = if line.is_empty() {
            line
        } else {
            line.strip_prefix(indent)?
        };
        let mut decoded = decode(stripped, hashes)?;
        if lines.peek().is_some() {
            decoded.push('\n');
        }
        // Escapes can add SQL lines without advancing the physical source.
        sql.append(&decoded, start_line + 1 + idx as u32, false);
    }
    Some(sql)
}

fn decode(text: &str, hashes: usize) -> Option<String> {
    if hashes == 0 {
        return unescape_c_style(text);
    }
    let marker = format!("\\{}", "#".repeat(hashes));
    let mut rest = text;
    let mut decoded = String::new();
    while let Some((plain, escaped)) = rest.split_once(&marker) {
        decoded.push_str(plain);
        if let Some(unicode) = escaped.strip_prefix("u{") {
            let (digits, tail) = unicode.split_once('}')?;
            decoded.push(char::from_u32(u32::from_str_radix(digits, 16).ok()?)?);
            rest = tail;
        } else {
            let ch = escaped.chars().next()?;
            decoded.push_str(&unescape_c_style(&format!("\\{ch}"))?);
            rest = &escaped[ch.len_utf8()..];
        }
    }
    decoded.push_str(rest);
    Some(decoded)
}
