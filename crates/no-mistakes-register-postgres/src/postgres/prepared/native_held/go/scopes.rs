//! Which names a Go statement declares.
use super::paths::{ident_target, named_children};
use super::returns::is_func;
use super::GoCtx;
use std::iter::successors;
use tree_sitter::Node;

/// The new variables on the left of `:=` in a declaration, a `range` clause or a receive.
pub(super) fn declared_names(node: Node<'_>, ctx: &GoCtx<'_>) -> Vec<String> {
    let declares = node.children(&mut node.walk()).any(|n| n.kind() == ":=");
    let left = node.child_by_field_name("left").filter(|_| declares);
    let names = left.map(named_children).unwrap_or_default();
    // With several names, `:=` assigns to one that the same block already declares.
    let may_reuse = node.kind() == "short_var_declaration" && names.len() > 1;
    names
        .into_iter()
        .filter_map(|name| ident_target(name, ctx))
        .filter(|name| !(may_reuse && in_same_block(name, node, ctx)))
        .collect()
}

/// Whether a declaration is outside every function.
pub(super) fn is_package_level(node: Node<'_>) -> bool {
    !successors(node.parent(), Node::parent).any(is_func)
}

/// Whether the function around `node` declares a variable or a parameter called `name`.
pub(super) fn declares(node: Node<'_>, name: &str, ctx: &GoCtx<'_>) -> bool {
    let func = successors(Some(node), Node::parent)
        .filter(|parent| is_func(*parent))
        .last();
    let mut stack = Vec::from_iter(func);
    while let Some(node) = stack.pop() {
        let found = match node.kind() {
            "parameter_declaration" | "variadic_parameter_declaration" | "var_spec" => {
                let mut cursor = node.walk();
                let mut names = node.children_by_field_name("name", &mut cursor);
                names.any(|n| ctx.text(n) == name)
            }
            "short_var_declaration" | "range_clause" | "receive_statement" => {
                declared_names(node, ctx).iter().any(|n| n == name)
            }
            _ => false,
        };
        if found {
            return true;
        }
        stack.extend(named_children(node));
    }
    false
}

fn in_same_block(name: &str, node: Node<'_>, ctx: &GoCtx<'_>) -> bool {
    let Some(list) = node.parent().filter(|n| n.kind() == "statement_list") else {
        return false;
    };
    let func = list.parent().and_then(|block| block.parent());
    let func = func.filter(|func| is_func(*func));
    let mut params = ["receiver", "parameters", "result"]
        .into_iter()
        .filter_map(|field| func?.child_by_field_name(field));
    let mut earlier = successors(node.prev_named_sibling(), Node::prev_named_sibling);
    let declares = |stmt: Node<'_>| match stmt.kind() {
        "short_var_declaration" => stmt
            .child_by_field_name("left")
            .is_some_and(|left| named_children(left).iter().any(|n| ctx.text(*n) == name)),
        "var_declaration" => has_name(stmt, name, ctx),
        _ => false,
    };
    params.any(|list| has_name(list, name, ctx)) || earlier.any(declares)
}

/// Whether a parameter list or a `var` declaration has a variable called `name`.
fn has_name(node: Node<'_>, name: &str, ctx: &GoCtx<'_>) -> bool {
    named_children(node).into_iter().any(|entry| {
        let mut cursor = entry.walk();
        let mut names = entry.children_by_field_name("name", &mut cursor);
        names.any(|n| ctx.text(n) == name)
            || (entry.kind() == "var_spec_list" && has_name(entry, name, ctx))
    })
}
