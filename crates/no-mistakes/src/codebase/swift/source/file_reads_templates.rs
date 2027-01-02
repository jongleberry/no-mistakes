fn eval_template(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, SwiftPathTemplate>,
) -> Option<SwiftPathTemplate> {
    if is_temp_expr(node, source) {
        return None;
    }
    match node.kind() {
        "line_string_literal" => eval_string_literal(node, source, bindings),
        "simple_identifier" => bindings.get(source[node.byte_range()].trim()).cloned(),
        "try_expression" => eval_template(node.child_by_field_name("expr")?, source, bindings),
        "parenthesized_expression" => eval_template(node.named_child(0)?, source, bindings),
        "call_expression" => eval_call_path(node, source, bindings),
        _ => None,
    }
}

fn eval_string_literal(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, SwiftPathTemplate>,
) -> Option<SwiftPathTemplate> {
    let mut parts = Vec::new();
    let mut c = node.walk();
    for child in node.named_children(&mut c) {
        match child.kind() {
            "line_str_text" => {
                parts.push(SwiftPathPart::Literal(
                    source[child.byte_range()].to_string(),
                ));
            }
            "interpolated_expression" | "interpolation" => {
                let expr = child.named_child(0)?;
                parts.extend(eval_template(expr, source, bindings)?.parts);
            }
            _ => {}
        }
    }
    if parts.is_empty() {
        let raw = source[node.byte_range()]
            .strip_prefix('"')?
            .strip_suffix('"')?;
        return (!raw.is_empty()).then(|| SwiftPathTemplate::from_literal(raw.to_string()));
    }
    Some(SwiftPathTemplate { parts })
}

fn eval_call_path(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, SwiftPathTemplate>,
) -> Option<SwiftPathTemplate> {
    let callee = node.child(0)?;
    let text = source[callee.byte_range()].trim();
    if text == "URL" {
        return call_args(node, source)
            .into_iter()
            .find_map(|(label, expr)| {
                (label.as_deref() == Some("fileURLWithPath"))
                    .then(|| eval_template(expr, source, bindings))?
            });
    }
    if text.ends_with(".appendingPathComponent") || text.ends_with(".appending") {
        let base_expr = callee.child(0)?;
        let arg = call_args(node, source).into_iter().next().map(|(_, e)| e)?;
        let right = eval_template(arg, source, bindings)?;
        if is_root_anchor(base_expr, source) {
            return Some(right);
        }
        let mut parts = eval_template(base_expr, source, bindings)?.parts;
        parts.push(SwiftPathPart::Literal("/".to_string()));
        parts.extend(right.parts);
        return Some(SwiftPathTemplate { parts });
    }
    None
}

fn is_temp_expr(node: Node<'_>, source: &str) -> bool {
    let text = &source[node.byte_range()];
    text.contains("temporaryDirectory") || text.contains("NSTemporaryDirectory")
}

fn is_root_anchor(node: Node<'_>, source: &str) -> bool {
    let text = source[node.byte_range()].trim();
    text == "root" || text == "current" || text.contains("currentDirectoryPath")
}

fn split_slashes(values: Vec<String>) -> Vec<String> {
    values
        .into_iter()
        .flat_map(|v| {
            v.split('/')
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect()
}
