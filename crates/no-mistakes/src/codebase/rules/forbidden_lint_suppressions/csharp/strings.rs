use tree_sitter::Node;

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
