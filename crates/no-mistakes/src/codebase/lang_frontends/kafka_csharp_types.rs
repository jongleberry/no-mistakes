use tree_sitter::Node;

pub(super) fn has_confluent_kafka_reference(root: Node<'_>, source: &str) -> bool {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if matches!(
            node.kind(),
            "using_directive" | "qualified_name" | "alias_qualified_name"
        ) {
            let compact: String = text(node, source).split_whitespace().collect();
            if compact.contains("Confluent.Kafka") {
                return true;
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    false
}

pub(super) fn clean_ident(raw: &str) -> &str {
    let trimmed = raw.trim();
    trimmed.strip_prefix('@').unwrap_or(trimmed)
}

pub(super) fn type_allowed(ty: &str, expected: &str) -> bool {
    ty.contains(expected) || matches!(ty.trim_end_matches('?'), "object" | "dynamic")
}

pub(super) fn infer_var_type<'a>(declarator: Node<'a>, source: &'a str) -> Option<&'a str> {
    let mut cursor = declarator.walk();
    for child in declarator.named_children(&mut cursor) {
        match child.kind() {
            "object_creation_expression" | "cast_expression" => {
                return child
                    .child_by_field_name("type")
                    .map(|n| text(n, source).trim());
            }
            "as_expression" => {
                return child
                    .child_by_field_name("right")
                    .map(|n| text(n, source).trim());
            }
            _ => {}
        }
    }
    None
}

pub(super) fn csharp_topic_literal(node: Node<'_>, source: &str) -> Option<String> {
    if node.has_error() {
        return None;
    }
    let val = match node.kind() {
        "string_literal" => {
            let raw = text(node, source);
            let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
            unescape_basic(inner)?
        }
        "verbatim_string_literal" => {
            let raw = text(node, source);
            raw.strip_prefix("@\"")?
                .strip_suffix('"')?
                .replace("\"\"", "\"")
        }
        "raw_string_literal" => {
            let raw = text(node, source);
            let q = raw.bytes().take_while(|b| *b == b'"').count();
            if q < 3 || raw.len() < q * 2 {
                return None;
            }
            raw[q..raw.len() - q].to_string()
        }
        "parenthesized_expression" => return csharp_topic_literal(node.named_child(0)?, source),
        _ => return None,
    };
    (!val.is_empty() && !val.contains(['\n', '\r'])).then_some(val)
}

pub(super) fn unescape_basic(inner: &str) -> Option<String> {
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
            't' => out.push('\t'),
            '0' => out.push('\0'),
            _ => return None,
        }
    }
    Some(out)
}

pub(super) fn is_regex_topic(topic: &str) -> bool {
    topic.starts_with('^') || topic.contains('*')
}

pub(super) fn unwrap_receiver<'a>(mut recv: Node<'a>, source: &str) -> Node<'a> {
    while recv.kind() == "parenthesized_expression"
        || (recv.kind() == "postfix_unary_expression"
            && text(recv, source).trim_end().ends_with('!'))
    {
        let Some(inner) = recv.named_child(0) else {
            break;
        };
        recv = inner;
    }
    recv
}

pub(super) fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    source.get(node.byte_range()).unwrap_or("")
}
