//! Go returns that leave the error set, so a deferred `if err != nil` runs.
use super::paths::{named_children, selector_call, selector_path};
use super::GoCtx;
use tree_sitter::Node;

/// The error variable that is known not to be nil when `node` returns: the named result when the
/// returned value is an error, otherwise the variable that the enclosing `if` checked.
pub(super) fn error_set_by_return(node: Node<'_>, ctx: &GoCtx<'_>) -> Option<String> {
    let mut checked = None;
    let mut inner = node;
    let func = loop {
        let parent = inner.parent()?;
        if is_func(parent) {
            break parent;
        }
        if checked.is_none() && parent.child_by_field_name("consequence") == Some(inner) {
            let condition = parent.child_by_field_name("condition")?;
            checked = name_not_nil(condition, ctx).map(|name| (name, parent));
        }
        inner = parent;
    };
    let value = node.named_child(0).and_then(|v| named_children(v).pop());
    let checked_name = checked.map(|(name, _)| name);
    let Some(result) = named_error_result(func, ctx) else {
        let (name, check) = checked?;
        return (!declared_below_body(name, check, ctx)).then(|| name.to_owned());
    };
    let is_set = match value {
        Some(value) => is_error_value(value, checked_name, ctx),
        None => checked_name == Some(result),
    };
    is_set.then(|| result.to_owned())
}

fn is_func(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "function_declaration" | "method_declaration" | "func_literal"
    )
}

/// The name in `err != nil`, alone or as an operand of `&&`.
fn name_not_nil<'a>(condition: Node<'a>, ctx: &GoCtx<'a>) -> Option<&'a str> {
    let left = condition.child_by_field_name("left")?;
    let right = condition.child_by_field_name("right")?;
    match ctx.text(condition.child_by_field_name("operator")?) {
        "!=" if right.kind() == "nil" && left.kind() == "identifier" => Some(ctx.text(left)),
        "&&" => name_not_nil(left, ctx).or_else(|| name_not_nil(right, ctx)),
        _ => None,
    }
}

fn named_error_result<'a>(func: Node<'a>, ctx: &GoCtx<'a>) -> Option<&'a str> {
    let last = named_children(func.child_by_field_name("result")?).pop()?;
    let ty = last.child_by_field_name("type")?;
    let name = last.child_by_field_name("name")?;
    (ctx.text(ty) == "error").then(|| ctx.text(name))
}

/// Whether a returned value is an error: the checked one or a call that wraps it, a new one, or a
/// sentinel such as `sql.ErrNoRows`.
fn is_error_value(value: Node<'_>, checked: Option<&str>, ctx: &GoCtx<'_>) -> bool {
    let is_checked = |node: Node<'_>| checked == Some(ctx.text(node));
    if let Some(path) = selector_path(value, ctx) {
        let name = path.rsplit('.').next().unwrap_or_default();
        return is_checked(value) || name.starts_with("Err");
    }
    let creates = selector_call(value, ctx).is_some_and(|(package, function)| {
        matches!(
            (package.as_str(), function.as_str()),
            ("errors", "New") | ("fmt", "Errorf")
        )
    });
    let args = value.child_by_field_name("arguments");
    creates || args.is_some_and(|args| named_children(args).into_iter().any(is_checked))
}

/// Whether `name` is declared again between the body of the function and `check`, so that the
/// check does not read the variable that a deferred function reads.
fn declared_below_body(name: &str, check: Node<'_>, ctx: &GoCtx<'_>) -> bool {
    let declares = |node: Node<'_>| {
        node.kind() == "short_var_declaration"
            && node
                .child_by_field_name("left")
                .is_some_and(|left| named_children(left).iter().any(|n| ctx.text(*n) == name))
    };
    std::iter::successors(Some(check), Node::parent)
        .take_while(|node| !is_func(*node))
        .any(|node| {
            let in_body = std::iter::successors(node.parent(), Node::parent)
                .find(|parent| parent.kind() != "statement_list")
                .is_some_and(|block| block.parent().is_some_and(is_func));
            let earlier =
                std::iter::successors(node.prev_named_sibling(), Node::prev_named_sibling);
            node.child_by_field_name("initializer")
                .is_some_and(declares)
                || (!in_body && earlier.into_iter().any(declares))
        })
}
