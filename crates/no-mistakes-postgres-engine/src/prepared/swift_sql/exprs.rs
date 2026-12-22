use super::args::first_sql_argument;
use super::literals::unwrap_parens;
use super::types::{clean_ident, Binding, ImportScope, Scope, SwiftPgType};
use crate::{EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlReceiverEvidence};
use no_mistakes_ts_analysis::text::line_number;
use tree_sitter::Node;

pub(super) fn unwrap_expr(mut node: Node<'_>) -> Node<'_> {
    loop {
        node = unwrap_parens(node);
        if matches!(node.kind(), "try_expression" | "await_expression") {
            let mut cursor = node.walk();
            if let Some(inner) = node
                .named_children(&mut cursor)
                .filter(|child| child.kind() != "try_operator")
                .last()
            {
                node = inner;
                continue;
            }
        }
        return node;
    }
}

pub(super) fn call_callee(call: Node<'_>) -> Option<Node<'_>> {
    call.named_child(0)
}

pub(super) fn call_suffix(call: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = call.walk();
    let found = call
        .named_children(&mut cursor)
        .find(|child| child.kind() == "call_suffix");
    found
}

pub(super) fn split_navigation<'a>(node: Node<'a>, source: &'a str) -> Option<(Node<'a>, &'a str)> {
    if node.kind() != "navigation_expression" {
        return None;
    }
    let target = node.named_child(0)?;
    let suffix = node.named_child(1)?;
    let member_node = suffix.named_child(0).unwrap_or(suffix);
    let member = clean_ident(source.get(member_node.byte_range())?);
    Some((target, member))
}

pub(super) fn resolve_binding(
    node: Node<'_>,
    source: &str,
    imports: &ImportScope,
    scope: &Scope,
) -> Option<Binding> {
    let node = unwrap_expr(node);
    if let Some(sql) = super::literals::extract_literal(node, source) {
        return Some(Binding::Sql(sql));
    }
    match node.kind() {
        "simple_identifier" | "identifier" => {
            let name = clean_ident(source.get(node.byte_range())?);
            scope.get(name).and_then(|entry| entry.binding.resolved())
        }
        "call_expression" => {
            let callee = call_callee(node)?;
            if let Some((target, member)) = split_navigation(callee, source) {
                let raw_target = source.get(target.byte_range())?;
                if member == "connect"
                    && matches!(
                        imports.resolve_type(raw_target),
                        Some(SwiftPgType::Connection)
                    )
                    && !scope.contains_key(clean_ident(raw_target))
                {
                    return Some(Binding::Connection);
                }
            }
            let raw_callee = source.get(callee.byte_range())?;
            if matches!(imports.resolve_type(raw_callee), Some(SwiftPgType::Client))
                && !scope.contains_key(clean_ident(raw_callee))
            {
                return Some(Binding::Client);
            }
            let factory = callee_factory_name(callee, source)?;
            let mut evidence = EmbeddedSqlReceiverEvidence::factory(factory);
            if let Some((target, _)) = split_navigation(callee, source) {
                match resolve_binding(target, source, imports, scope) {
                    Some(Binding::Unproven(inner)) => evidence.merge(inner),
                    Some(_) => return Some(Binding::UnknownPostgres),
                    None => evidence.mark_opaque(),
                }
            }
            Some(Binding::Unproven(evidence))
        }
        _ => None,
    }
}

fn callee_factory_name<'a>(callee: Node<'a>, source: &'a str) -> Option<&'a str> {
    if let Some((_, member)) = split_navigation(callee, source) {
        return Some(member);
    }
    if matches!(callee.kind(), "simple_identifier" | "identifier") {
        return Some(clean_ident(source.get(callee.byte_range())?));
    }
    None
}

pub(super) fn closure_binding_for_call(
    call: Node<'_>,
    source: &str,
    imports: &ImportScope,
    scope: &Scope,
) -> Option<Binding> {
    let callee = call_callee(call)?;
    let (target, member) = split_navigation(callee, source)?;
    let recv = resolve_binding(target, source, imports, scope)?;
    match (recv, member) {
        (Binding::Client, "withConnection") => Some(Binding::Connection),
        (Binding::Client | Binding::Connection | Binding::Transaction, "withTransaction") => {
            Some(Binding::Transaction)
        }
        (Binding::Unproven(evidence), "withConnection" | "withTransaction") => {
            Some(Binding::Unproven(evidence))
        }
        (Binding::UnknownPostgres, "withConnection" | "withTransaction") => {
            Some(Binding::UnknownPostgres)
        }
        _ => None,
    }
}

pub(super) fn executed_call(
    call: Node<'_>,
    source: &str,
    imports: &ImportScope,
    scope: &Scope,
) -> Option<EmbeddedSqlCall> {
    let callee = call_callee(call)?;
    let (target, method) = match split_navigation(callee, source) {
        Some((target, method)) => (Some(target), method),
        None if callee.kind() == "simple_identifier" => {
            (None, clean_ident(source.get(callee.byte_range())?))
        }
        None => return None,
    };
    if !super::is_executor(method) {
        return None;
    }
    let binding = target.and_then(|recv| resolve_binding(recv, source, imports, scope));
    let (literal, unproven_receiver_evidence) = match binding {
        Some(Binding::Client | Binding::Connection | Binding::Transaction) => {
            (first_sql_argument(call, source, imports, scope), None)
        }
        Some(Binding::Unproven(evidence)) => (None, Some(evidence)),
        _ => (None, None),
    };
    let (sql_text, sql_source_positions, kind) = match literal {
        Some(sql) => (Some(sql.text), sql.positions, EmbeddedSqlKind::Inline),
        None => (None, Vec::new(), EmbeddedSqlKind::Dynamic),
    };
    Some(EmbeddedSqlCall {
        execution_range: (call.start_byte() as u32, call.end_byte() as u32),
        line: line_number(source, call.start_byte() as u32) as u32,
        callee: method.to_owned(),
        kind,
        sql_text,
        sql_source_positions,
        unproven_receiver_evidence,
        ..Default::default()
    })
}
