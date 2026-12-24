use super::super::assignment_type::merge_annotation;
use super::exprs::resolve_binding;
use super::literals::extract_literal;
use super::types::{clean_ident, type_tail, Binding, CommandState, NpgsqlType, Scope, UsingScope};
use crate::EmbeddedSqlReceiverEvidence;
use tree_sitter::Node;

pub(super) fn executed_method_parts<'a>(
    node: Node<'a>,
) -> Option<(Node<'a>, Option<Node<'a>>, usize)> {
    let function = node.child_by_field_name("function")?;
    let conditional = no_mistakes_csharp::conditional_access_context(node);
    let (method_node, receiver) = if let Some(context) = conditional {
        if !context.initial_chain {
            return None;
        }
        match function.kind() {
            "member_access_expression" | "member_binding_expression" => {
                (function.child_by_field_name("name")?, None)
            }
            _ => return None,
        }
    } else {
        match function.kind() {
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
        }
    };
    let start = conditional.map_or(node.start_byte(), |context| context.outermost.start_byte());
    Some((method_node, receiver, start))
}

pub(super) fn resolve_invocation_binding(
    node: Node<'_>,
    declared_type: Option<&str>,
    source: &str,
    usings: &UsingScope,
    scope: &Scope,
) -> Option<Binding> {
    let function = node.child_by_field_name("function")?;
    let (method, receiver, name_node) = match function.kind() {
        "member_access_expression" => {
            let name_node = function.child_by_field_name("name")?;
            (
                simple_name(name_node, source)?,
                function.child_by_field_name("expression"),
                Some(name_node),
            )
        }
        "identifier" => (clean_ident(source.get(function.byte_range())?), None, None),
        _ => return None,
    };
    if let Some(receiver) = receiver {
        if method == "Create" {
            let raw_recv = source.get(receiver.byte_range())?;
            if matches!(usings.resolve_type(raw_recv), Some(NpgsqlType::DataSource))
                && !scope.contains_key(clean_ident(raw_recv))
            {
                return Some(Binding::DataSource);
            }
        }
    }
    let recv_binding = receiver.and_then(|recv| resolve_binding(recv, None, source, usings, scope));
    if let Some(binding) = recv_binding
        .as_ref()
        .and_then(|binding| known_method_binding(binding, method, node, source))
    {
        return Some(binding);
    }
    if receiver.is_some()
        && recv_binding
            .as_ref()
            .is_some_and(|binding| !matches!(binding, Binding::Unproven(_)))
    {
        return merge_annotation(Some(Binding::UnknownPostgres), declared_type, usings);
    }
    let mut evidence = EmbeddedSqlReceiverEvidence::default();
    match recv_binding {
        Some(Binding::Unproven(inner)) => evidence.merge(inner),
        None if receiver.is_some() => evidence.mark_opaque(),
        _ => {}
    }
    if let Some(name_node) = name_node {
        insert_generic_type_evidence(name_node, source, &mut evidence);
    }
    evidence.insert_factory(method);
    merge_annotation(Some(Binding::Unproven(evidence)), declared_type, usings)
}

fn simple_name<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let identifier = if node.kind() == "generic_name" {
        node.named_child(0)?
    } else {
        node
    };
    if identifier.kind() != "identifier" {
        return None;
    }
    Some(clean_ident(source.get(identifier.byte_range())?))
}

fn insert_generic_type_evidence(
    name_node: Node<'_>,
    source: &str,
    evidence: &mut EmbeddedSqlReceiverEvidence,
) {
    if name_node.kind() != "generic_name" {
        return;
    }
    let mut cursor = name_node.walk();
    let Some(type_args) = name_node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "type_argument_list")
    else {
        return;
    };
    let mut args_cursor = type_args.walk();
    for arg in type_args.named_children(&mut args_cursor) {
        if let Some(raw) = source.get(arg.byte_range()) {
            evidence.insert_type(&type_tail(raw));
        }
    }
}

fn known_method_binding(
    binding: &Binding,
    method: &str,
    node: Node<'_>,
    source: &str,
) -> Option<Binding> {
    match (binding, method) {
        (Binding::DataSource, "OpenConnection" | "OpenConnectionAsync") => {
            Some(Binding::Connection)
        }
        (Binding::DataSource, "CreateCommand") => {
            let sql = first_argument(node).and_then(|arg| extract_literal(arg, source));
            Some(Binding::Command(CommandState {
                creation: node.start_byte(),
                sql: vec![sql],
                has_connection: true,
                transaction_valid: true,
            }))
        }
        (Binding::Connection, "BeginTransaction" | "BeginTransactionAsync") => {
            Some(Binding::Transaction)
        }
        (Binding::Connection, "CreateCommand") => Some(Binding::Command(CommandState {
            creation: node.start_byte(),
            sql: vec![None],
            has_connection: true,
            transaction_valid: true,
        })),
        _ => None,
    }
}

fn first_argument(call: Node<'_>) -> Option<Node<'_>> {
    let args = call.child_by_field_name("arguments")?;
    let mut cursor = args.walk();
    let arg = args
        .named_children(&mut cursor)
        .find(|child| child.kind() == "argument")?;
    arg.named_children(&mut arg.walk()).last()
}
