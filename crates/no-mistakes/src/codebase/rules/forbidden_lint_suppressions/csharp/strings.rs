use super::super::Suppression;
use tree_sitter::Node;

pub(super) fn parse_pragma(node: Node<'_>, source: &str) -> Option<Suppression> {
    let raw = source.get(node.byte_range())?;
    let stripped = strip_pragma_comments(raw);
    let trimmed = stripped.trim();
    let mut rest = trimmed.strip_prefix('#').unwrap_or(trimmed).trim_start();
    for keyword in ["pragma", "warning", "disable"] {
        rest = rest.strip_prefix(keyword)?;
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            return None;
        }
        rest = rest.trim_start();
    }
    let mut rules: Vec<String> = rest
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect();
    rules.sort();
    rules.dedup();
    Some(Suppression {
        directive: "#pragma warning disable".to_string(),
        rules,
        oxlint_rules: Vec::new(),
        line: node.start_position().row + 1,
    })
}

pub(super) fn string_literal_value(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "string_literal" => {
            let text = source.get(node.byte_range())?;
            let inner = text.strip_prefix('"')?.strip_suffix('"')?;
            unescape_standard_string(inner)
        }
        "verbatim_string_literal" => {
            let text = source.get(node.byte_range())?;
            let inner = text.strip_prefix("@\"")?.strip_suffix('"')?;
            Some(inner.replace("\"\"", "\""))
        }
        "raw_string_literal" => {
            let text = source.get(node.byte_range())?;
            let quotes = text.bytes().take_while(|b| *b == b'"').count();
            if quotes < 3 || text.len() < quotes * 2 {
                return None;
            }
            Some(text[quotes..text.len() - quotes].trim().to_string())
        }
        "parenthesized_expression" => string_literal_value(node.named_child(0)?, source),
        _ => None,
    }
}

fn unescape_standard_string(inner: &str) -> Option<String> {
    if !inner.contains('\\') {
        return Some(inner.to_string());
    }
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next()? {
            '"' => out.push('"'),
            '\'' => out.push('\''),
            '\\' => out.push('\\'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            '0' => out.push('\0'),
            _ => return None,
        }
    }
    Some(out)
}

pub(super) fn strip_pragma_comments(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/') {
            break;
        }
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            while i < bytes.len() && !(bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/')) {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            out.push(' ');
            continue;
        }
        let ch = raw[i..].chars().next().expect("valid utf8 boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}
