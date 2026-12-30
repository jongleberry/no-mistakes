use super::env::{
    eval_receiver, mux_verb, parse_go_pattern, seed_params, string_literal, GoHelper, RouterState,
};
use super::mount::{handle_mount, handler_name};
use super::walk::{visit_node, WalkSink};
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::HashMap;
use tree_sitter::Node;

pub(super) fn handle_call(
    node: Node<'_>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &mut HashMap<String, RouterState>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    let Some(func) = node.child_by_field_name("function") else {
        return;
    };
    let args = call_args(node);
    if func.kind() == "selector_expression" {
        let field = func
            .child_by_field_name("field")
            .and_then(|n| source.get(n.byte_range()))
            .unwrap_or("");
        let Some(recv) = func.child_by_field_name("operand") else {
            return;
        };
        let owner = super::constructors::router_owner(recv, source, env).map(str::to_owned);
        if matches!(field, "HandleFunc" | "Handle") {
            // A receiver's struct may be declared in another file. Preserve the
            // net/http registration shape unless a local field type contradicts it.
            let receiver = if recv.kind() == "selector_expression"
                && !env.contains_key(&source[recv.byte_range()])
            {
                RouterState::Prefix(String::new())
            } else {
                eval_receiver(recv, source, env)
            };
            if let (RouterState::Prefix(base), Some(raw), Some(h)) = (
                receiver,
                args.first().and_then(|a| string_literal(*a, source)),
                args.get(1).and_then(|a| handler_name(*a, source)),
            ) {
                if let Some((method, pat)) = parse_go_pattern(&raw) {
                    let implicit_head = method == "GET";
                    out.push(NativeRouteFact {
                        method,
                        path: join_if(&base, &pat),
                        handler: h,
                        line: node.start_position().row + 1,
                        implicit_head,
                    });
                    sink.owners.push(owner);
                }
            }
            return;
        }
        if let Some(method) = mux_verb(field) {
            if let (state, Some(raw), Some(h)) = (
                eval_receiver(recv, source, env),
                args.first().and_then(|a| string_literal(*a, source)),
                args.get(1).and_then(|a| handler_name(*a, source)),
            ) {
                let accept_empty = matches!(&state, RouterState::Prefix(base) if !base.is_empty());
                let (RouterState::Prefix(base) | RouterState::PartialGroup(base)) = state else {
                    return;
                };
                if raw.starts_with('/') || (accept_empty && raw.is_empty()) {
                    out.push(NativeRouteFact {
                        method: method.to_string(),
                        path: join_if(&base, &raw),
                        handler: h,
                        line: node.start_position().row + 1,
                        implicit_head: false,
                    });
                    sink.owners.push(owner);
                }
            }
            return;
        }
        if field == "Route" && depth < 4 {
            if let (
                parent @ (RouterState::Prefix(_) | RouterState::PartialGroup(_)),
                Some(prefix),
                Some(cb),
            ) = (
                eval_receiver(recv, source, env),
                args.first().and_then(|a| string_literal(*a, source)),
                args.get(1).filter(|a| a.kind() == "func_literal"),
            ) {
                if prefix.starts_with('/') {
                    let mut sub_env = seed_params(*cb, source);
                    if let Some(first_param) = first_param_name(*cb, source) {
                        sub_env.insert(first_param, parent.nested(&prefix));
                    }
                    if let Some(body) = cb.child_by_field_name("body") {
                        let mut nested = Vec::new();
                        let prev = std::mem::take(&mut sink.owners);
                        visit_node(
                            body,
                            source,
                            helpers,
                            &mut sub_env,
                            depth + 1,
                            sink,
                            &mut nested,
                        );
                        sink.owners = prev;
                        sink.owners.resize(out.len() + nested.len(), owner);
                        out.extend(nested);
                    }
                }
            }
            return;
        }
        if field == "Mount" && depth < 4 {
            handle_mount(recv, &args, owner, source, helpers, env, depth, sink, out);
            return;
        }
    }
    if depth == 0 {
        super::link::record_call(
            func,
            &args,
            source,
            helpers,
            env,
            node.start_position().row + 1,
            sink,
        );
    }
    if depth >= 4 || func.kind() != "identifier" {
        return;
    }
    if let Some(helper) = source.get(func.byte_range()).and_then(|n| helpers.get(n)) {
        if !helper.param_name.is_empty() {
            if let Some(state @ (RouterState::Prefix(_) | RouterState::PartialGroup(_))) = args
                .get(helper.param_index)
                .map(|a| eval_receiver(*a, source, env))
            {
                let name = &source[func.byte_range()];
                if sink.caller.as_deref() == Some(name) || !sink.active.insert(name.to_owned()) {
                    return;
                }
                sink.mounted.insert(name.to_owned());
                let mut sub_env = HashMap::new();
                sub_env.insert(helper.param_name.clone(), state);
                let mut nested = Vec::new();
                let prev = std::mem::take(&mut sink.owners);
                visit_node(
                    helper.body,
                    source,
                    helpers,
                    &mut sub_env,
                    depth + 1,
                    sink,
                    &mut nested,
                );
                sink.owners = prev;
                sink.active.remove(name);
                sink.owners.resize(out.len() + nested.len(), None);
                out.extend(nested);
            }
        }
    }
}

pub(super) use super::mount::join_if;

fn call_args(node: Node<'_>) -> Vec<Node<'_>> {
    node.child_by_field_name("arguments")
        .map(|args| args.named_children(&mut args.walk()).collect())
        .unwrap_or_default()
}

fn first_param_name(func: Node<'_>, source: &str) -> Option<String> {
    let param = func.child_by_field_name("parameters")?.named_child(0)?;
    source
        .get(param.child_by_field_name("name")?.byte_range())
        .map(str::to_string)
}
