use tree_sitter::Node;

pub(super) fn nav_suffix_ident<'a>(nav: Node<'a>, source: &'a str) -> Option<&'a str> {
    let suffix = nav.child_by_field_name("suffix")?;
    let mut cursor = suffix.walk();
    let ident = suffix
        .named_children(&mut cursor)
        .find(|n| n.kind() == "simple_identifier")?;
    Some(text(ident, source).trim())
}

pub(super) fn call_arguments<'a>(
    call: Node<'a>,
    source: &'a str,
) -> Vec<(Option<&'a str>, Node<'a>)> {
    let mut cursor = call.walk();
    let Some(suffix) = call
        .named_children(&mut cursor)
        .find(|n| matches!(n.kind(), "call_suffix" | "constructor_suffix"))
    else {
        return Vec::new();
    };
    let mut sc = suffix.walk();
    let container = suffix
        .named_children(&mut sc)
        .find(|n| n.kind() == "value_arguments")
        .unwrap_or(suffix);
    let mut ac = container.walk();
    container
        .named_children(&mut ac)
        .filter(|n| n.kind() == "value_argument")
        .filter_map(|arg| {
            let label = arg
                .child_by_field_name("name")
                .map(|n| text(n, source).trim());
            let value = arg.child_by_field_name("value")?;
            Some((label, value))
        })
        .collect()
}

pub(super) fn find_labeled_arg<'a>(
    args: &[(Option<&'a str>, Node<'a>)],
    label: &str,
) -> Option<Node<'a>> {
    args.iter()
        .find_map(|(name, expr)| (*name == Some(label)).then_some(*expr))
}

pub(super) fn collect_array_topics(expr: Node<'_>, source: &str, out: &mut Vec<String>) {
    if expr.kind() != "array_literal" {
        return;
    }
    let mut cursor = expr.walk();
    for elem in expr.named_children(&mut cursor) {
        push_consume_topic(elem, source, out);
    }
}

pub(super) fn push_consume_topic(expr: Node<'_>, source: &str, out: &mut Vec<String>) {
    if let Some(topic) = swift_topic_literal(expr, source) {
        if !topic.starts_with('^') && !topic.contains('*') {
            out.push(topic);
        }
    }
}

pub(super) fn swift_topic_literal(node: Node<'_>, source: &str) -> Option<String> {
    if node.has_error() || !matches!(node.kind(), "line_string_literal" | "raw_string_literal") {
        return None;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "interpolated_expression" {
            return None;
        }
    }
    let raw = text(node, source);
    let hashes = raw.bytes().take_while(|b| *b == b'#').count();
    let trimmed = raw
        .get(hashes..raw.len().checked_sub(hashes)?)?
        .strip_prefix('"')?
        .strip_suffix('"')?;
    let val = if hashes > 0 {
        if trimmed.contains(&format!("\\{}", "#".repeat(hashes))) {
            return None;
        }
        trimmed.to_string()
    } else {
        super::kafka_csharp_types::unescape_basic(trimmed)?
    };
    (!val.is_empty() && !val.contains(['\n', '\r'])).then_some(val)
}

pub(super) fn is_producer_message_callee(callee: Node<'_>, source: &str) -> bool {
    let compact: String = text(callee, source).split_whitespace().collect();
    let base = compact.split('<').next().unwrap_or(&compact);
    matches!(base, "KafkaProducerMessage" | "Kafka.KafkaProducerMessage")
}

pub(super) fn is_consumption_strategy_context(
    expr: Node<'_>,
    callee: Node<'_>,
    source: &str,
) -> bool {
    if callee.kind() == "navigation_expression" {
        if let Some(target) = callee.child_by_field_name("target") {
            let compact: String = text(target, source).split_whitespace().collect();
            return compact.ends_with("ConsumptionStrategy");
        }
    }
    let Some(parent) = expr.parent() else {
        return false;
    };
    match parent.kind() {
        "value_argument" => parent
            .child_by_field_name("name")
            .is_some_and(|n| text(n, source).trim() == "consumptionStrategy"),
        "assignment" => parent
            .child_by_field_name("target")
            .or_else(|| parent.named_child(0))
            .is_some_and(|t| text(t, source).trim().ends_with("consumptionStrategy")),
        _ => false,
    }
}

pub(super) fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    source.get(node.byte_range()).unwrap_or("")
}
