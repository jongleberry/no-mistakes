//! Swift `do`/`catch` lowering.
use super::super::model::{Handler, StmtIr};
use super::error_names::takes_every_error;
use super::helpers::extract_scope;
use super::stmts::extract_stmts;
use super::{find_child, SwiftCtx};
use tree_sitter::Node;

pub(super) fn extract_do(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    let body = find_child(node, "statements")
        .map(|s| extract_stmts(s, ctx))
        .unwrap_or_default();
    let mut handlers = Vec::new();
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        if child.kind() == "catch_block" {
            let body = find_child(child, "statements")
                .map(|s| extract_scope(s, ctx))
                .unwrap_or_default();
            let (types, wider) = caught_types(child, ctx);
            handlers.push(Handler {
                body,
                types,
                wider,
                filtered: find_child(child, "where_clause").is_some(),
                takes_cancellation: false,
            });
        }
    }
    if handlers.is_empty() {
        out.push(StmtIr::Block {
            body,
            runs_defers: true,
            propagates_return: true,
        });
    } else {
        out.push(StmtIr::Try {
            body,
            runs_defers: true,
            handlers,
            end_can_throw: false,
            else_body: Vec::new(),
            finally_body: Vec::new(),
        });
    }
}

/// The type or pattern that a `catch` clause names, and the wider names that take all of it.
/// `None` takes every error: no pattern, `let error`, `_`, the standard `Error`, or `NSError`, to
/// which every Swift error converts.
fn caught_types(clause: Node<'_>, ctx: &SwiftCtx<'_>) -> (Option<Vec<String>>, Vec<String>) {
    let Some(pattern) = clause.child_by_field_name("error") else {
        return (None, Vec::new());
    };
    let mut cursor = pattern.walk();
    let parts: Vec<_> = pattern.named_children(&mut cursor).collect();
    let kinds: Vec<_> = parts.iter().map(Node::kind).collect();
    let (name, wider) = match kinds[..] {
        ["wildcard_pattern"] | ["value_binding_pattern", "simple_identifier"] => {
            return (None, Vec::new());
        }
        [.., "user_type" | "existential_type"] => match ctx.text(parts[parts.len() - 1]) {
            ty if takes_every_error(ty, pattern.start_byte(), ctx.error_names) => {
                return (None, Vec::new());
            }
            name => (name.to_owned(), Vec::new()),
        },
        ["user_type", "simple_identifier", ..] => enum_case(pattern, &parts, false, ctx),
        ["value_binding_pattern", "user_type", "simple_identifier", ..] => {
            enum_case(pattern, &parts[1..], true, ctx)
        }
        _ => (ctx.text(pattern).to_owned(), Vec::new()),
    };
    (Some(vec![name]), wider)
}

/// The name of an enum case pattern and the names that take all of it. A payload that tests a
/// value, as in `failed(404)`, stays in the name because it lets other errors of the case past.
fn enum_case(
    pattern: Node<'_>,
    parts: &[Node<'_>],
    binds_names: bool,
    ctx: &SwiftCtx<'_>,
) -> (String, Vec<String>) {
    let enum_type = ctx.text(parts[0]).to_owned();
    let case = format!("{enum_type}.{}", ctx.text(parts[1]));
    let mut payload = parts[2..].iter().filter(|part| part.kind() == "pattern");
    if payload.all(|part| takes_any_value(*part, binds_names)) {
        (case, vec![enum_type])
    } else {
        (ctx.text(pattern).to_owned(), vec![enum_type, case])
    }
}

/// Whether a payload pattern only binds a name or is `_`. A bare name binds after a leading
/// `let` and is compared with otherwise. `let code?` lets `nil` past.
fn takes_any_value(part: Node<'_>, binds_names: bool) -> bool {
    let mut cursor = part.walk();
    let kinds: Vec<_> = part.children(&mut cursor).map(|n| n.kind()).collect();
    match kinds[..] {
        ["wildcard_pattern"] | ["value_binding_pattern", "simple_identifier"] => true,
        ["simple_identifier"] => binds_names,
        _ => false,
    }
}
