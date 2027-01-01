fn is_sink_call(node: Node<'_>, source: &str) -> bool {
    if node.kind() != "call_expression" {
        return false;
    }
    let Some(callee) = node.child(0) else { return false };
    let text = source[callee.byte_range()].trim();
    matches!(text, "String" | "Data" | "NSString" | "NSData") || text.ends_with(".contents")
}

fn sink_path_arg<'a>(node: Node<'a>, source: &str) -> Option<Node<'a>> {
    call_args(node, source).into_iter().find_map(|(label, expr)| {
        matches!(label.as_deref(), Some("contentsOf" | "contentsOfFile" | "atPath"))
            .then_some(expr)
    })
}

fn call_args<'a>(node: Node<'a>, source: &str) -> Vec<(Option<String>, Node<'a>)> {
    let mut c = node.walk();
    let Some(suffix) = node.named_children(&mut c).find(|n| n.kind() == "call_suffix") else {
        return Vec::new();
    };
    let mut sc = suffix.walk();
    let Some(args) = suffix.named_children(&mut sc).find(|n| n.kind() == "value_arguments") else {
        return Vec::new();
    };
    let mut ac = args.walk();
    args.named_children(&mut ac)
        .filter(|n| n.kind() == "value_argument")
        .filter_map(|arg| {
            let label = arg
                .child_by_field_name("name")
                .map(|n| source[n.byte_range()].trim().to_string());
            let expr = arg.child_by_field_name("value")?;
            Some((label, expr))
        })
        .collect()
}

fn call_name(node: Node<'_>, source: &str) -> Option<String> {
    if node.kind() != "call_expression" {
        return None;
    }
    let callee = node.child(0)?;
    let name = source[callee.byte_range()].trim().rsplit('.').next()?;
    (!name.is_empty() && name.chars().all(|ch| ch.is_alphanumeric() || ch == '_'))
        .then(|| name.to_string())
}

fn build_helper_call(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, SwiftPathTemplate>,
    inside_sink: bool,
) -> Option<SwiftPathHelperCall> {
    let name = call_name(node, source)?;
    let args: Vec<_> = call_args(node, source)
        .into_iter()
        .map(|(_, expr)| eval_template(expr, source, bindings).and_then(|t| t.as_literals()))
        .collect();
    if !inside_sink && args.iter().all(Option::is_none) {
        return None;
    }
    Some(SwiftPathHelperCall { name, args, inside_sink })
}

fn unwrap_swift_expr(mut node: Node<'_>) -> Option<Node<'_>> {
    while matches!(node.kind(), "try_expression" | "parenthesized_expression") {
        node = if node.kind() == "try_expression" {
            node.child_by_field_name("expr")?
        } else {
            node.named_child(0)?
        };
    }
    Some(node)
}

fn parse_delegate(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, SwiftPathTemplate>,
) -> Option<(String, Vec<Option<SwiftPathTemplate>>)> {
    let inner = unwrap_swift_expr(node)?;
    let name = call_name(inner, source)?;
    let args = call_args(inner, source)
        .into_iter()
        .map(|(_, expr)| eval_template(expr, source, bindings))
        .collect();
    Some((name, args))
}

fn return_expr(func: Node<'_>) -> Option<Node<'_>> {
    let mut stack = vec![func];
    while let Some(node) = stack.pop() {
        if node.kind() == "control_transfer_statement" {
            let mut c = node.walk();
            return node.named_children(&mut c).next();
        }
        let mut c = node.walk();
        for child in node.named_children(&mut c) {
            stack.push(child);
        }
    }
    None
}

fn collect_calls<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    if node.kind() == "call_expression" {
        out.push(node);
    }
    let mut c = node.walk();
    for child in node.named_children(&mut c) {
        collect_calls(child, out);
    }
}

fn record_sink_read(
    call: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, SwiftPathTemplate>,
    local_calls: &BTreeMap<String, SwiftPathHelperCall>,
    facts: &mut SwiftFileReadFacts,
) {
    let Some(arg) = sink_path_arg(call, source).filter(|e| !is_temp_expr(*e, source)) else {
        return;
    };
    if let Some(segs) = eval_template(arg, source, bindings).and_then(|t| t.as_literals()) {
        facts.direct_paths.push(split_slashes(segs));
        return;
    }
    let Some(inner) = unwrap_swift_expr(arg) else {
        return;
    };
    if call_name(inner, source).is_some() {
        if let Some(hc) = build_helper_call(inner, source, bindings, true) {
            facts.helper_calls.push(hc);
        }
    } else if inner.kind() == "simple_identifier" {
        if let Some(hc) = local_calls.get(source[inner.byte_range()].trim()) {
            facts.helper_calls.push(hc.clone());
        }
    }
}

fn resolve_local_helpers(helpers: &mut [SwiftPathHelper]) {
    for _ in 0..6 {
        let mut changed = false;
        let snapshot = helpers.to_vec();
        for helper in helpers.iter_mut() {
            if helper.template.is_some() {
                continue;
            }
            let Some((ref target_name, ref args)) = helper.delegate else {
                continue;
            };
            if let Some(target) = snapshot
                .iter()
                .find(|h| h.name == *target_name && h.template.is_some())
            {
                if let Some(resolved) = target.template.as_ref().and_then(|t| t.compose(args)) {
                    helper.template = Some(resolved);
                    helper.is_reader |= target.is_reader;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}
