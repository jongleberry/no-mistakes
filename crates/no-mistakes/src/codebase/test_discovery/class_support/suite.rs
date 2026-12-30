use super::{children, Node};

pub(super) fn suite_annotation(node: Node<'_>, source: &str, kotlin: bool) -> bool {
    if kotlin {
        return children(node).any(|entry| kotlin_suite(entry, source));
    }
    let Some(name) = node.child_by_field_name("name") else {
        return false;
    };
    match simple_name(name, source) {
        "Suite" => true,
        "RunWith" => node.child_by_field_name("arguments").is_some_and(|args| {
            children(args).any(|arg| {
                let literal = arg.child_by_field_name("value").unwrap_or(arg);
                literal.kind() == "class_literal"
                    && children(literal)
                        .any(|ty| matches!(simple_name(ty, source), "Suite" | "Enclosed"))
            })
        }),
        _ => false,
    }
}

// An annotation with arguments wraps the user type in a constructor call.
// Its arguments (including class literals and strings) are not annotation names.
fn kotlin_suite(entry: Node<'_>, source: &str) -> bool {
    let ty = if entry.kind() == "constructor_invocation" {
        children(entry).find(|n| n.kind() == "user_type")
    } else {
        Some(entry)
    };
    ty.is_some_and(|ty| match simple_name(ty, source) {
        "Suite" => true,
        "RunWith" => !source[entry.byte_range()].contains("Parameterized::class"),
        _ => false,
    })
}

fn simple_name<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    source[node.byte_range()]
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .trim()
}
