fn sink_path_arg<'a>(node: Node<'a>, source: &str) -> Option<Node<'a>> {
    if node.kind() != "call_expression" {
        return None;
    }
    let text = source[node.child(0)?.byte_range()].trim();
    let constructor = matches!(
        text,
        "String"
            | "Swift.String"
            | "Data"
            | "NSString"
            | "NSData"
            | "Foundation.Data"
            | "Foundation.NSString"
            | "Foundation.NSData"
    );
    if !constructor && !text.ends_with(".contents") {
        return None;
    }
    call_args(node, source)
        .into_iter()
        .find_map(|(label, expr)| {
            matches!(
                (constructor, label.as_deref()),
                (true, Some("contentsOf" | "contentsOfFile")) | (false, Some("atPath"))
            )
            .then_some(expr)
        })
}

fn call_args<'a>(node: Node<'a>, source: &str) -> Vec<(Option<String>, Node<'a>)> {
    let mut c = node.walk();
    let Some(suffix) = node
        .named_children(&mut c)
        .find(|n| n.kind() == "call_suffix")
    else {
        return Vec::new();
    };
    let mut sc = suffix.walk();
    let Some(args) = suffix
        .named_children(&mut sc)
        .find(|n| n.kind() == "value_arguments")
    else {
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
    let args = call_args(node, source)
        .into_iter()
        .map(|(label, expr)| (label, eval_template(expr, source, bindings)))
        .collect();
    Some(SwiftPathHelperCall {
        name,
        args,
        inside_sink,
    })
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
) -> Option<SwiftPathHelperCall> {
    build_helper_call(unwrap_swift_expr(node)?, source, bindings, false)
}

fn return_expr(func: Node<'_>) -> Option<Node<'_>> {
    let mut stack = vec![func];
    while let Some(node) = stack.pop() {
        if node.kind() == "control_transfer_statement"
            && node
                .child(0)
                .is_some_and(|keyword| keyword.kind() == "return")
        {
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
    arg: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, SwiftPathTemplate>,
    local_calls: &BTreeMap<String, SwiftPathHelperCall>,
    facts: &mut SwiftFileReadFacts,
) {
    if is_temp_expr(arg, source) {
        return;
    }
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
            let Some(call) = &helper.delegate else {
                continue;
            };
            if let Some((resolved, reader)) = snapshot
                .iter()
                .filter(|h| h.name == call.name)
                .find_map(|h| Some((h.apply(call)?, h.is_reader)))
            {
                helper.template = Some(resolved);
                helper.is_reader |= reader;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}
