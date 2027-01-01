fn func_params(func: Node<'_>, source: &str) -> BTreeMap<String, SwiftPathTemplate> {
    let mut params = BTreeMap::new();
    let mut c = func.walk();
    for (idx, param) in func
        .named_children(&mut c)
        .filter(|n| n.kind() == "parameter")
        .enumerate()
    {
        if let Some(name) = param.child_by_field_name("name") {
            let ident = source[name.byte_range()].trim().to_string();
            params.insert(ident, SwiftPathTemplate { parts: vec![SwiftPathPart::Param(idx)] });
        }
    }
    params
}

fn collect_bindings(
    func: Node<'_>,
    source: &str,
    mut bindings: BTreeMap<String, SwiftPathTemplate>,
) -> BTreeMap<String, SwiftPathTemplate> {
    let mut stack = vec![func];
    while let Some(node) = stack.pop() {
        if node.kind() == "property_declaration" {
            let name = node.child_by_field_name("name").and_then(|p| {
                p.child_by_field_name("bound_identifier").or(Some(p))
            });
            if let (Some(name), Some(value)) = (name, node.child_by_field_name("value")) {
                if let Some(t) = eval_template(value, source, &bindings) {
                    bindings.insert(source[name.byte_range()].trim().to_string(), t);
                }
            }
        }
        let mut c = node.walk();
        let start = stack.len();
        stack.extend(node.named_children(&mut c));
        stack[start..].reverse();
    }
    bindings
}

fn collect_locals<T: Clone>(
    func: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, SwiftPathTemplate>,
    mut parse: impl FnMut(Node<'_>) -> Option<T>,
) -> BTreeMap<String, T> {
    let mut out = BTreeMap::new();
    let mut stack = vec![func];
    while let Some(node) = stack.pop() {
        if node.kind() == "property_declaration" {
            let name = node
                .child_by_field_name("name")
                .and_then(|p| p.child_by_field_name("bound_identifier").or(Some(p)));
            if let (Some(name), Some(value)) = (name, node.child_by_field_name("value")) {
                let ident = source[name.byte_range()].trim().to_string();
                if eval_template(value, source, bindings).is_some() {
                    out.remove(&ident);
                } else if !is_temp_expr(value, source) {
                    if let Some(inner) = unwrap_swift_expr(value) {
                        if !is_sink_call(inner, source) {
                            if let Some(val) = parse(inner) {
                                out.insert(ident, val);
                            } else if inner.kind() == "simple_identifier" {
                                if let Some(val) = out.get(source[inner.byte_range()].trim()).cloned() {
                                    out.insert(ident, val);
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut c = node.walk();
        let start = stack.len();
        stack.extend(node.named_children(&mut c));
        stack[start..].reverse();
    }
    out
}

fn collect_local_calls(
    func: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, SwiftPathTemplate>,
) -> BTreeMap<String, SwiftPathHelperCall> {
    collect_locals(func, source, bindings, |inner| {
        build_helper_call(inner, source, bindings, true)
    })
}

fn collect_local_delegates(
    func: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, SwiftPathTemplate>,
) -> BTreeMap<String, (String, Vec<Option<SwiftPathTemplate>>)> {
    collect_locals(func, source, bindings, |inner| {
        parse_delegate(inner, source, bindings)
    })
}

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
                parts.push(SwiftPathPart::Literal(source[child.byte_range()].to_string()));
            }
            "interpolated_expression" | "interpolation" => {
                let expr = child.named_child(0)?;
                parts.extend(eval_template(expr, source, bindings)?.parts);
            }
            _ => {}
        }
    }
    if parts.is_empty() {
        let raw = source[node.byte_range()].strip_prefix('"')?.strip_suffix('"')?;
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
        return call_args(node, source).into_iter().find_map(|(label, expr)| {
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
