use super::retry::compact;
use super::syntax::{children, text};
use tree_sitter::Node;

fn constant(node: Node<'_>, s: &str, id: &str) -> Option<u32> {
    let function = std::iter::successors(node.parent(), Node::parent)
        .find(|p| matches!(p.kind(), "function_declaration" | "method_declaration"))?;
    let mut stack = vec![function];
    let mut local = None;
    while let Some(n) = stack.pop() {
        if n.kind() == "identifier" && text(n, s) == id && n != node {
            let parent = n.parent()?;
            match parent.kind() {
                "const_spec"
                    if parent.start_byte() < node.start_byte()
                        && super::scope_end(n) >= node.end_byte() =>
                {
                    local = Some(value(parent, s)?);
                }
                "parameter_declaration" | "range_clause" | "var_spec" => return None,
                "expression_list"
                    if parent.parent()?.child_by_field_name("left") == Some(parent) =>
                {
                    return None
                }
                _ => {}
            }
        }
        stack.extend(children(n));
    }
    local.or_else(|| {
        children(function.parent()?)
            .filter(|n| n.kind() == "const_declaration")
            .flat_map(children)
            .find(|spec| {
                spec.child_by_field_name("name")
                    .is_some_and(|name| text(name, s) == id)
            })
            .and_then(|spec| value(spec, s))
    })
}

fn value(spec: Node<'_>, s: &str) -> Option<u32> {
    let values = spec.child_by_field_name("value")?;
    text(values, s).parse().ok()
}

pub(super) fn bounded(n: Node<'_>, s: &str) -> bool {
    let Some(clause) = children(n).find(|c| c.kind() == "for_clause") else {
        return false;
    };
    let (Some(init), Some(test), Some(step)) = (
        clause.child_by_field_name("initializer"),
        clause.child_by_field_name("condition"),
        clause.child_by_field_name("update"),
    ) else {
        return false;
    };
    let (Some(id), Some(limit)) = (
        init.child_by_field_name("left"),
        test.child_by_field_name("right"),
    ) else {
        return false;
    };
    let id = text(id, s);
    compact(init, s) == format!("{id}:=0")
        && compact(step, s) == format!("{id}++")
        && compact(test, s) == format!("{id}<{}", text(limit, s))
        && match limit.kind() {
            "int_literal" => text(limit, s).parse().ok(),
            "identifier" => constant(limit, s, text(limit, s)),
            _ => None,
        }
        .is_some_and(|v| v > 1)
}
