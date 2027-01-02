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
            params.insert(
                ident,
                SwiftPathTemplate {
                    parts: vec![SwiftPathPart::Param(idx)],
                },
            );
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
            let name = node
                .child_by_field_name("name")
                .and_then(|p| p.child_by_field_name("bound_identifier").or(Some(p)));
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
                        if sink_path_arg(inner, source).is_none() {
                            if let Some(val) = parse(inner) {
                                out.insert(ident, val);
                            } else if inner.kind() == "simple_identifier" {
                                if let Some(val) =
                                    out.get(source[inner.byte_range()].trim()).cloned()
                                {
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
) -> BTreeMap<String, SwiftPathHelperCall> {
    collect_locals(func, source, bindings, |inner| {
        parse_delegate(inner, source, bindings)
    })
}

include!("file_reads_templates.rs");
