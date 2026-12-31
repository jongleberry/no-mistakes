//! Go returns that leave an error nil, so a deferred `if err != nil` does not run.
use super::paths::named_children;
use super::GoCtx;
use std::collections::BTreeSet;
use std::iter::successors;
use tree_sitter::Node;

/// The names that are nil when `node` returns, as far as a deferred function can see: a named
/// error result that is returned as `nil`, and a name whose returned value belongs to an inner
/// variable that hides it. Any other name may be set.
pub(super) fn nil_on_return(node: Node<'_>, ctx: &GoCtx<'_>) -> BTreeSet<String> {
    let mut nil = BTreeSet::new();
    let values = node.named_child(0);
    let func = successors(node.parent(), Node::parent).find(|parent| is_func(*parent));
    let result = func.and_then(|func| named_error_result(func, ctx));
    let last = values.and_then(|values| named_children(values).pop());
    if last.is_some_and(|value| value.kind() == "nil") {
        nil.extend(result.map(str::to_owned));
    }
    let mut stack: Vec<_> = values.into_iter().collect();
    while let Some(value) = stack.pop() {
        stack.extend(named_children(value));
        let name = ctx.text(value);
        if value.kind() == "identifier" && Some(name) != result && is_hidden(name, node, ctx) {
            nil.insert(name.to_owned());
        }
    }
    nil
}

pub(super) fn is_func(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "function_declaration" | "method_declaration" | "func_literal"
    )
}

fn named_error_result<'a>(func: Node<'a>, ctx: &GoCtx<'a>) -> Option<&'a str> {
    let last = named_children(func.child_by_field_name("result")?).pop()?;
    let ty = last.child_by_field_name("type")?;
    let name = last.child_by_field_name("name")?;
    (ctx.text(ty) == "error").then(|| ctx.text(name))
}

/// Whether `:=` declares `name` again in a block, `if`, `switch` or `for` between the body of the
/// function and `node`.
fn is_hidden(name: &str, node: Node<'_>, ctx: &GoCtx<'_>) -> bool {
    let declares = |node: Node<'_>| {
        matches!(node.kind(), "short_var_declaration" | "range_clause")
            && node.children(&mut node.walk()).any(|n| n.kind() == ":=")
            && node
                .child_by_field_name("left")
                .is_some_and(|left| named_children(left).iter().any(|n| ctx.text(*n) == name))
    };
    successors(Some(node), Node::parent)
        .take_while(|node| !is_func(*node))
        .any(|node| {
            let in_body = successors(node.parent(), Node::parent)
                .find(|parent| parent.kind() != "statement_list")
                .is_some_and(|block| block.parent().is_some_and(is_func));
            let mut earlier = successors(node.prev_named_sibling(), Node::prev_named_sibling);
            let init = node.child_by_field_name("initializer");
            init.is_some_and(declares)
                || named_children(node)
                    .into_iter()
                    .any(|n| n.kind() == "range_clause" && declares(n))
                || (!in_body && earlier.any(declares))
        })
}
