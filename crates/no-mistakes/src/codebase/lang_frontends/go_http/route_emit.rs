use super::calls::join_if;
use super::env::{string_literal, RouterState};
use super::link::GoLocalGap;
use super::walk::WalkSink;
use crate::codebase::lang_frontends::http_evidence::{normalize_http_method, NativeRouteFact};
use tree_sitter::Node;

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
    if matches!(state, RouterState::Tainted) {
        let route = NativeRouteFact {
            method,
            path: join_if("", raw),
            handler,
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
        sink.owners.push((owner, None));
        return;
    }
    let Some(base) = state.prefix() else {
        return;
    };
    out.push(NativeRouteFact {
        method,
        path: join_if(base, raw),
        handler,
        line,
        implicit_head: false,
    });
    sink.owners.push((owner, state.slot()));
    if matches!(state, RouterState::UnknownParameter) {
        sink.gaps.push(line);
    }
}
