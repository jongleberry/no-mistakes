use super::super::assignment_type::merge_annotation;
use super::commands::{apply_command_args, apply_command_initializer};
use super::invocations::resolve_invocation_binding;
use super::literals::unwrap_parens;
use super::types::{clean_ident, type_tail, Binding, CommandState, NpgsqlType, Scope, UsingScope};
use crate::{EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlReceiverEvidence};
use no_mistakes_ts_analysis::text::line_number;
use tree_sitter::Node;

pub(super) fn unwrap_expr<'a>(mut node: Node<'a>, source: &str) -> Node<'a> {
    loop {
        node = unwrap_parens(node);
        if node.kind() == "await_expression" {
            if let Some(inner) = node.named_child(0) {
                node = inner;
                continue;
            }
        }
        if node.kind() == "invocation_expression" {
            if let Some(receiver) = configure_await_receiver(node, source) {
                node = receiver;
                continue;
            }
        }
        return node;
    }
}

fn configure_await_receiver<'a>(node: Node<'a>, source: &str) -> Option<Node<'a>> {
    let function = node.child_by_field_name("function")?;
    if function.kind() != "member_access_expression" {
        return None;
    }
    let name = function.child_by_field_name("name")?;
    if source.get(name.byte_range()).map(clean_ident) != Some("ConfigureAwait") {
        return None;
    }
    function.child_by_field_name("expression")
}

pub(super) fn resolve_binding(
    node: Node<'_>,
    declared_type: Option<&str>,
    source: &str,
    usings: &UsingScope,
    scope: &Scope,
) -> Option<Binding> {
    let node = unwrap_expr(node, source);
    match node.kind() {
        "identifier" => {
            let name = clean_ident(source.get(node.byte_range())?);
            let binding = scope.get(name).and_then(|entry| entry.binding.resolved());
            merge_annotation(binding, declared_type, usings)
        }
        "object_creation_expression" => {
            let type_node = node.child_by_field_name("type")?;
            let raw = source.get(type_node.byte_range())?;
            match usings.resolve_type(raw) {
                Some(kind) => resolve_object_creation(node, kind, source, usings, scope),
                None => merge_annotation(
                    Some(Binding::Unproven(
                        EmbeddedSqlReceiverEvidence::constructor_type(&type_tail(raw)),
                    )),
                    declared_type,
                    usings,
                ),
            }
        }
        "implicit_object_creation_expression" => {
            match declared_type.and_then(|raw| usings.resolve_type(raw)) {
                Some(kind) => resolve_object_creation(node, kind, source, usings, scope),
                None => declared_type.map(|raw| {
                    Binding::Unproven(EmbeddedSqlReceiverEvidence::constructor_type(&type_tail(
                        raw,
                    )))
                }),
            }
        }
        "invocation_expression" => {
            resolve_invocation_binding(node, declared_type, source, usings, scope)
        }
        "cast_expression" => {
            let type_node = node.child_by_field_name("type")?;
            let raw = source.get(type_node.byte_range())?;
            match usings.resolve_type(raw) {
                Some(kind) => resolve_object_creation(node, kind, source, usings, scope),
                None => merge_annotation(None, declared_type, usings),
            }
        }
        _ => None,
    }
}

pub(super) fn executed_call(
    node: Node<'_>,
    source: &str,
    usings: &UsingScope,
    scope: &Scope,
) -> Option<Vec<EmbeddedSqlCall>> {
    let function = node.child_by_field_name("function")?;
    let (method_node, receiver) = match function.kind() {
        "member_access_expression" => (
            function.child_by_field_name("name")?,
            function.child_by_field_name("expression"),
        ),
        "conditional_access_expression" => {
            let member = function.named_children(&mut function.walk()).last()?;
            (member.child_by_field_name("name")?, None)
        }
        "identifier" => (function, None),
        _ => return None,
    };
    let method = clean_ident(source.get(method_node.byte_range())?);
    if !super::is_executor(method) {
        return None;
    }
    let binding = receiver.and_then(|recv| resolve_binding(recv, None, source, usings, scope));
    let (sql, unproven_receiver_evidence) = match binding {
        Some(Binding::Command(state)) if state.has_connection && state.transaction_valid => {
            (state.sql, None)
        }
        Some(Binding::Unproven(evidence)) => (vec![None], Some(evidence)),
        _ => (vec![None], None),
    };
    Some(
        sql.into_iter()
            .map(|sql| {
                let (sql_text, sql_source_positions, kind) = match sql {
                    Some(sql) => {
                        let sql = super::parameters::positional(sql);
                        (Some(sql.text), sql.positions, EmbeddedSqlKind::Inline)
                    }
                    None => (None, Vec::new(), EmbeddedSqlKind::Dynamic),
                };
                EmbeddedSqlCall {
                    execution_range: (node.start_byte() as u32, node.end_byte() as u32),
                    line: line_number(source, node.start_byte() as u32) as u32,
                    callee: method.to_owned(),
                    kind,
                    unproven_receiver_evidence: unproven_receiver_evidence.clone(),
                    sql_text,
                    sql_source_positions,
                    ..Default::default()
                }
            })
            .collect(),
    )
}

fn resolve_object_creation(
    node: Node<'_>,
    kind: NpgsqlType,
    source: &str,
    usings: &UsingScope,
    scope: &Scope,
) -> Option<Binding> {
    match kind {
        NpgsqlType::Connection => Some(Binding::Connection),
        NpgsqlType::DataSource => Some(Binding::DataSource),
        NpgsqlType::Builder => Some(Binding::UnknownPostgres),
        NpgsqlType::Transaction => None,
        NpgsqlType::Command => {
            let mut state = CommandState {
                creation: node.start_byte(),
                sql: vec![None],
                has_connection: false,
                transaction_valid: true,
            };
            if let Some(args) = node.child_by_field_name("arguments").or_else(|| {
                let mut cursor = node.walk();
                let found = node
                    .named_children(&mut cursor)
                    .find(|child| child.kind() == "argument_list");
                found
            }) {
                apply_command_args(args, &mut state, source, usings, scope);
            }
            if let Some(init) = node.child_by_field_name("initializer").or_else(|| {
                let mut cursor = node.walk();
                let found = node
                    .named_children(&mut cursor)
                    .find(|child| child.kind() == "initializer_expression");
                found
            }) {
                apply_command_initializer(init, &mut state, source, usings, scope);
            }
            Some(Binding::Command(state))
        }
    }
}
