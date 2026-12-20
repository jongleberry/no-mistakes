use std::collections::HashMap;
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

pub(super) fn collect_declared_types(root: Node<'_>, source: &str) -> HashMap<String, Vec<String>> {
    let mut types: HashMap<String, Vec<String>> = HashMap::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "parameter" | "property_declaration" => {
                if let (Some(ty), Some(name)) = (
                    node.child_by_field_name("type"),
                    node.child_by_field_name("name"),
                ) {
                    push_type(&mut types, text(name, source), text(ty, source));
                }
            }
            "variable_declaration" => collect_var_decl(node, source, &mut types),
            _ => {}
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    types
}

fn collect_var_decl(node: Node<'_>, source: &str, types: &mut HashMap<String, Vec<String>>) {
    let Some(ty_node) = node.child_by_field_name("type") else {
        return;
    };
    let ty_text = text(ty_node, source).trim();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() != "variable_declarator" {
            continue;
        }
        let Some(name) = child.child_by_field_name("name") else {
            continue;
        };
        let inferred = if ty_text == "var" {
            infer_var_type(child, source)
        } else {
            Some(ty_text.to_string())
        };
        if let Some(resolved) = inferred {
            push_type(types, text(name, source), &resolved);
        }
    }
}

fn infer_var_type(declarator: Node<'_>, source: &str) -> Option<String> {
    let mut cursor = declarator.walk();
    for child in declarator.named_children(&mut cursor) {
        if child.kind() == "object_creation_expression" {
            return child
                .child_by_field_name("type")
                .map(|n| text(n, source).trim().to_string());
        }
    }
    None
}

fn push_type(types: &mut HashMap<String, Vec<String>>, name: &str, ty: &str) {
    let trimmed = name.trim();
    let clean = trimmed.strip_prefix('@').unwrap_or(trimmed);
    types
        .entry(clean.to_string())
        .or_default()
        .push(ty.trim().to_string());
}

pub(super) fn receiver_allowed(
    receiver: Node<'_>,
    source: &str,
    types: &HashMap<String, Vec<String>>,
    expected: &str,
) -> bool {
    let raw = text(receiver, source).trim();
    let ident = raw.strip_prefix("this.").unwrap_or(raw);
    let ident = ident.strip_prefix('@').unwrap_or(ident);
    let Some(decls) = types.get(ident) else {
        return true;
    };
    decls
        .iter()
        .any(|ty| ty.contains(expected) || matches!(ty.as_str(), "object" | "dynamic"))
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

pub(super) fn find_arg<'a>(
    args: &[(Option<&'a str>, Node<'a>)],
    names: &[&str],
    pos: usize,
) -> Option<Node<'a>> {
    if let Some((_, expr)) = args
        .iter()
        .find(|(name, _)| name.is_some_and(|n| names.contains(&n)))
    {
        return Some(*expr);
    }
    args.get(pos)
        .and_then(|(name, expr)| name.is_none().then_some(*expr))
}

pub(super) fn is_regex_topic(topic: &str) -> bool {
    topic.starts_with('^') || topic.contains('*')
}

pub(super) fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    source.get(node.byte_range()).unwrap_or("")
}
