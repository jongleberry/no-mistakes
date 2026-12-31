pub(super) fn visit_node(
    node: Node<'_>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &mut HashMap<String, RouterState>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    let mut locals = HashSet::new();
    let mut shadowed = super::mounted_scope::ShadowedHistory::default();
    let alias_start = sink.owner_aliases.len();
    visit_node_scoped(
        node,
        source,
        helpers,
        env,
        &mut locals,
        &mut shadowed,
        depth,
        sink,
        out,
    );
    sink.owner_aliases.truncate(alias_start);
    shadowed.restore(sink);
}

#[expect(
    clippy::too_many_arguments,
    reason = "Tracks block-local Go declarations separately from outer assignments"
)]
fn visit_node_scoped(
    node: Node<'_>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &mut HashMap<String, RouterState>,
    locals: &mut HashSet<String>,
    shadowed: &mut super::mounted_scope::ShadowedHistory,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    match node.kind() {
        "short_var_declaration" | "assignment_statement" => {
            if let (Some(left), Some(right)) = (
                node.child_by_field_name("left"),
                node.child_by_field_name("right"),
            ) {
                for (name, binding, same_router) in
                    assignment_bindings(left, right, source, env, sink)
                {
                    if node.kind() == "short_var_declaration" && locals.insert(name.clone()) {
                        shadowed.shadow(&name, sink);
                    } else if !same_router {
                        super::mounted::clear_var_history(&name, sink);
                    }
                    env.insert(name, binding);
                }
            }
        }
        "var_spec" => visit_var_spec(node, source, env, locals, shadowed, sink),
        "block"
        | "if_statement"
        | "for_statement"
        | "expression_switch_statement"
        | "type_switch_statement"
        | "expression_case"
        | "type_case"
        | "default_case" => {
            let mut block_env = env.clone();
            let mut block_locals = HashSet::new();
            let mut block_shadowed = super::mounted_scope::ShadowedHistory::default();
            let alias_start = sink.owner_aliases.len();
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                visit_node_scoped(
                    child,
                    source,
                    helpers,
                    &mut block_env,
                    &mut block_locals,
                    &mut block_shadowed,
                    depth,
                    sink,
                    out,
                );
            }
            sink.owner_aliases.truncate(alias_start);
            block_shadowed.restore(sink);
            for (k, v) in block_env {
                if !block_locals.contains(&k) && env.get(&k) != Some(&v) {
                    env.insert(k, v);
                }
            }
        }
        "call_expression" => handle_call(node, source, helpers, env, depth, sink, out),
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                visit_node_scoped(
                    child, source, helpers, env, locals, shadowed, depth, sink, out,
                );
            }
        }
    }
}
