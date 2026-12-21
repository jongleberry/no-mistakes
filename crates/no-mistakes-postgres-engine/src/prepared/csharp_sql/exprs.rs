use super::commands::{apply_command_args, apply_command_initializer};
use super::literals::{extract_literal, unwrap_parens};
use super::types::{clean_ident, Binding, CommandState, NpgsqlType, Scope, UsingScope};
use crate::{EmbeddedSqlCall, EmbeddedSqlKind};
use no_mistakes_ts_analysis::text::line_number;
use tree_sitter::Node;

pub(super) fn unwrap_expr(mut node: Node<'_>) -> Node<'_> {
    loop {
        node = unwrap_parens(node);
        if node.kind() == "await_expression" {
            if let Some(inner) = node.named_child(0) {
                node = inner;
                continue;
            }
        }
        return node;
    }
}

pub(super) fn resolve_binding(
    node: Node<'_>,
    declared_type: Option<NpgsqlType>,
    source: &str,
    usings: &UsingScope,
    scope: &Scope,
) -> Option<Binding> {
    let node = unwrap_expr(node);
    match node.kind() {
        "identifier" => {
            let name = clean_ident(source.get(node.byte_range())?);
            scope.get(name).map(|(binding, _)| binding.clone())
        }
        "object_creation_expression" => {
            let type_node = node.child_by_field_name("type")?;
            let kind = usings.resolve_type(source.get(type_node.byte_range())?)?;
            resolve_object_creation(node, kind, source, usings, scope)
        }
        "implicit_object_creation_expression" => {
            resolve_object_creation(node, declared_type?, source, usings, scope)
        }
        "invocation_expression" => resolve_invocation_binding(node, source, usings, scope),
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
    let sql = match binding {
        Some(Binding::Command(state)) if state.has_connection && state.transaction_valid => {
            state.sql
        }
        _ => Vec::new(),
    };
    let unknown = sql.is_empty();
    Some(
        sql.into_iter()
            .map(Some)
            .chain(unknown.then_some(None))
            .map(|sql| {
                let (sql_text, sql_source_positions, kind) = match sql {
                    Some(sql) => (Some(sql.text), sql.positions, EmbeddedSqlKind::Inline),
                    None => (None, Vec::new(), EmbeddedSqlKind::Dynamic),
                };
                EmbeddedSqlCall {
                    execution_range: (node.start_byte() as u32, node.end_byte() as u32),
                    line: line_number(source, node.start_byte() as u32) as u32,
                    callee: method.to_owned(),
                    kind,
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
        NpgsqlType::Transaction => None,
        NpgsqlType::Command => {
            let mut state = CommandState {
                creation: node.start_byte(),
                sql: Vec::new(),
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

fn resolve_invocation_binding(
    node: Node<'_>,
    source: &str,
    usings: &UsingScope,
    scope: &Scope,
) -> Option<Binding> {
    let function = node.child_by_field_name("function")?;
    if function.kind() != "member_access_expression" {
        return None;
    }
    let method = clean_ident(source.get(function.child_by_field_name("name")?.byte_range())?);
    let receiver = function.child_by_field_name("expression")?;
    if method == "Create" {
        let raw_recv = source.get(receiver.byte_range())?;
        if matches!(usings.resolve_type(raw_recv), Some(NpgsqlType::DataSource))
            && !scope.contains_key(clean_ident(raw_recv))
        {
            return Some(Binding::DataSource);
        }
    }
    let recv_binding = resolve_binding(receiver, None, source, usings, scope)?;
    match (recv_binding, method) {
        (Binding::DataSource, "OpenConnection" | "OpenConnectionAsync") => {
            Some(Binding::Connection)
        }
        (Binding::DataSource, "CreateCommand") => {
            let sql = first_argument(node).and_then(|arg| extract_literal(arg, source));
            Some(Binding::Command(CommandState {
                creation: node.start_byte(),
                sql: sql.into_iter().collect(),
                has_connection: true,
                transaction_valid: true,
            }))
        }
        (Binding::Connection, "BeginTransaction" | "BeginTransactionAsync") => {
            Some(Binding::Transaction)
        }
        (Binding::Connection, "CreateCommand") => Some(Binding::Command(CommandState {
            creation: node.start_byte(),
            sql: Vec::new(),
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
