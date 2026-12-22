use super::exprs::resolve_binding;
use super::literals::extract_literal;
use super::types::{clean_ident, Binding, CommandState, Scope, UsingScope};
use tree_sitter::Node;

pub(super) fn apply_command_args(
    args: Node<'_>,
    state: &mut CommandState,
    source: &str,
    usings: &UsingScope,
    scope: &Scope,
) {
    let mut cursor = args.walk();
    for (position, arg) in args
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "argument")
        .enumerate()
    {
        let label = arg
            .child_by_field_name("name")
            .and_then(|name| source.get(name.byte_range()))
            .map(clean_ident);
        let Some(expr) = arg.named_children(&mut arg.walk()).last() else {
            continue;
        };
        let slot = match label {
            Some("cmdText") => Some(0),
            Some("connection") => Some(1),
            Some("transaction") => Some(2),
            Some(_) => None,
            None => Some(position),
        };
        match slot {
            Some(0) => state.sql = extract_literal(expr, source).into_iter().collect(),
            Some(1) => {
                state.has_connection = matches!(
                    resolve_binding(expr, None, source, usings, scope),
                    Some(Binding::Connection)
                );
            }
            Some(2) => apply_command_property(state, "Transaction", expr, source, usings, scope),
            _ => {}
        }
    }
}

pub(super) fn apply_command_initializer(
    init: Node<'_>,
    state: &mut CommandState,
    source: &str,
    usings: &UsingScope,
    scope: &Scope,
) {
    let mut cursor = init.walk();
    for item in init
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "assignment_expression")
    {
        let Some(left) = item.child_by_field_name("left") else {
            continue;
        };
        let Some(right) = item.child_by_field_name("right") else {
            continue;
        };
        let prop = clean_ident(source.get(left.byte_range()).unwrap_or_default());
        apply_command_property(state, prop, right, source, usings, scope);
    }
}

pub(super) fn apply_command_property(
    state: &mut CommandState,
    prop: &str,
    right: Node<'_>,
    source: &str,
    usings: &UsingScope,
    scope: &Scope,
) {
    match prop {
        "CommandText" => state.sql = extract_literal(right, source).into_iter().collect(),
        "Connection" => {
            state.has_connection = matches!(
                resolve_binding(right, None, source, usings, scope),
                Some(Binding::Connection)
            );
        }
        "Transaction" => {
            state.transaction_valid = super::exprs::unwrap_expr(right, source).kind()
                == "null_literal"
                || matches!(
                    resolve_binding(right, None, source, usings, scope),
                    Some(Binding::Transaction)
                );
        }
        _ => {}
    }
}
