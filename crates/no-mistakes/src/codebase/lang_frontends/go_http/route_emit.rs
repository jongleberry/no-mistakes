use super::calls::join_if;
use super::env::{eval_receiver, string_literal, RouterState};
use super::link::GoLocalGap;
use super::walk::WalkSink;
use crate::codebase::lang_frontends::http_evidence::{normalize_http_method, NativeRouteFact};
use std::collections::HashMap;
use tree_sitter::Node;

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
pub(super) fn handle_chi_method(
    recv: Node<'_>,
    args: &[Node<'_>],
    owner: Option<String>,
    source: &str,
    env: &HashMap<String, RouterState>,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
    line: usize,
) -> bool {
    if !super::constructors::imports_chi(recv, source) || args.len() < 3 {
        return false;
    }
    let state = eval_receiver(recv, source, env);
    if !state.is_router() {
        return false;
    }
    let (Some(raw), Some(h)) = (
        string_literal(args[1], source).filter(|s| s.starts_with('/')),
        super::mount::handler_name(args[2], source),
    ) else {
        return true;
    };
    let method = parse_http_method(args[0], source).unwrap_or_else(|| {
        sink.local_gaps.push(GoLocalGap {
            line,
            message: format!(
                "Cannot resolve Chi HTTP method on line {line}. Matching all methods."
            ),
            routes: Vec::new(),
        });
        "*".to_owned()
    });
    push_state_route(state, method, &raw, h, owner, line, sink, out);
    true
}

pub(super) fn parse_http_method(node: Node<'_>, source: &str) -> Option<String> {
    if let Some(lit) = string_literal(node, source) {
        return Some(normalize_http_method(&lit));
    }
    if node.kind() == "selector_expression" {
        let name = match source.get(node.child_by_field_name("field")?.byte_range())? {
            "MethodGet" => "GET",
            "MethodPost" => "POST",
            "MethodPut" => "PUT",
            "MethodPatch" => "PATCH",
            "MethodDelete" => "DELETE",
            "MethodHead" => "HEAD",
            "MethodOptions" => "OPTIONS",
            "MethodConnect" => "CONNECT",
            "MethodTrace" => "TRACE",
            _ => return None,
        };
        return Some(name.to_owned());
    }
    None
}

#[expect(
    clippy::too_many_arguments,
    reason = "Shared route emitter for Chi and Gorilla"
)]
pub(super) fn push_state_route(
    state: RouterState,
    method: String,
    raw: &str,
    handler: String,
    owner: Option<String>,
    line: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    let mut emitted = false;
    for branch in state.branches() {
        if let Some(suffix) = branch.tainted_suffix() {
            let route = NativeRouteFact {
                method: method.clone(),
                path: join_if(suffix, raw),
                handler: handler.clone(),
                line,
                implicit_head: false,
            };
            sink.local_gaps.push(GoLocalGap {
                line,
                message: format!(
                    "Cannot resolve Go router prefix on line {line}. Keeping the unmounted route."
                ),
                routes: vec![route.clone()],
            });
            out.push(route);
            sink.owners.push((owner.clone(), None));
            emitted = true;
            continue;
        }
        let Some(base) = branch.prefix() else {
            continue;
        };
        out.push(NativeRouteFact {
            method: method.clone(),
            path: join_if(base, raw),
            handler: handler.clone(),
            line,
            implicit_head: false,
        });
        sink.owners.push((owner.clone(), branch.slot()));
        emitted = true;
        if matches!(branch, RouterState::UnknownParameter) {
            sink.gaps.push(line);
        }
    }
    if emitted && raw.starts_with('/') {
        super::calls_verb::save_mounted_local(
            owner.as_deref(),
            NativeRouteFact {
                method,
                path: raw.to_owned(),
                handler,
                line,
                implicit_head: false,
            },
            sink,
        );
    }
}
