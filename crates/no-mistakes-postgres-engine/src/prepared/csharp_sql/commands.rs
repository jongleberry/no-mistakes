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
    let mut positional = 0usize;
    for arg in args
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "argument")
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
            None => {
                let current = positional;
                positional += 1;
                Some(current)
            }
        };
        match slot {
            Some(0) => state.sql = extract_literal(expr, source),
            Some(1) => {
                state.has_connection = matches!(
                    resolve_binding(expr, None, source, usings, scope),
                    Some(Binding::Connection)
                );
            }
            Some(2) => {
                state.transaction_valid = matches!(
                    resolve_binding(expr, None, source, usings, scope),
                    Some(Binding::Transaction)
                );
            }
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
        "CommandText" => state.sql = extract_literal(right, source),
        "Connection" => {
            state.has_connection = matches!(
                resolve_binding(right, None, source, usings, scope),
                Some(Binding::Connection)
            );
        }
        "Transaction" => {
            state.transaction_valid = matches!(
                resolve_binding(right, None, source, usings, scope),
                Some(Binding::Transaction)
            );
        }
        _ => {}
    }
}
