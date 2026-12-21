use super::super::literal_sql::{unescape_c_style, LiteralSql};
use no_mistakes_ts_analysis::text::line_number;
use tree_sitter::Node;

pub(super) fn extract_literal(node: Node<'_>, source: &str) -> Option<LiteralSql> {
    let node = unwrap_parens(node);
    match node.kind() {
        "string_literal" => extract_regular_string(node, source),
        "verbatim_string_literal" => extract_verbatim_string(node, source),
        "raw_string_literal" => extract_raw_string(node, source),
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

fn extract_regular_string(node: Node<'_>, source: &str) -> Option<LiteralSql> {
    let raw = source.get(node.byte_range())?;
    let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
    if inner.contains('\n') {
        return None;
    }
    let unescaped = unescape_c_style(inner)?;
    let mut sql = LiteralSql::new();
    let line = line_number(source, node.start_byte() as u32) as u32;
    sql.append(&unescaped, line, false);
    Some(sql)
}

fn extract_verbatim_string(node: Node<'_>, source: &str) -> Option<LiteralSql> {
    let raw = source.get(node.byte_range())?;
    let inner = raw.strip_prefix("@\"")?.strip_suffix('"')?;
    let unescaped = inner.replace("\"\"", "\"");
    let mut sql = LiteralSql::new();
    let line = line_number(source, node.start_byte() as u32) as u32;
    sql.append(&unescaped, line, true);
    Some(sql)
}

fn extract_raw_string(node: Node<'_>, source: &str) -> Option<LiteralSql> {
    let raw = source.get(node.byte_range())?;
    let quote_count = raw.bytes().take_while(|byte| *byte == b'"').count();
    if quote_count < 3 || raw.len() < quote_count * 2 {
        return None;
    }
    let delim = &raw[..quote_count];
    let inner = raw.strip_prefix(delim)?.strip_suffix(delim)?;
    let start_line = line_number(source, node.start_byte() as u32) as u32;
    if !inner.contains('\n') {
        let mut sql = LiteralSql::new();
        sql.append(inner, start_line, false);
        return Some(sql);
    }
    let after_open = inner
        .strip_prefix("\r\n")
        .or_else(|| inner.strip_prefix('\n'))?;
    let last_nl = after_open.rfind('\n')?;
    let indent = &after_open[last_nl + 1..];
    if !indent.chars().all(|ch| ch == ' ' || ch == '\t') {
        return None;
    }
    let body = after_open[..last_nl].trim_end_matches('\r');
    let mut normalized = String::new();
    for (idx, line) in body.split('\n').enumerate() {
        if idx > 0 {
            normalized.push('\n');
        }
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        let stripped = line.strip_prefix(indent)?;
        normalized.push_str(stripped);
    }
    let mut sql = LiteralSql::new();
    sql.append(&normalized, start_line + 1, true);
    Some(sql)
}
