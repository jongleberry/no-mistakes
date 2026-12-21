use super::{children, text, Node, State};

pub(super) fn nodes(root: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let mut stack = vec![root];
    std::iter::from_fn(move || {
        let next = stack.pop()?;
        let start = stack.len();
        stack.extend(children(next));
        stack[start..].reverse();
        Some(next)
    })
}

pub(super) fn args(call: Node<'_>, cs: bool) -> Option<Node<'_>> {
    if cs {
        call.child_by_field_name("arguments")
    } else {
        call.named_child(1)?.named_child(0)
    }
}

pub(super) fn constructed(mut n: Node<'_>, name: &str, s: &str, cs: bool) -> bool {
    while matches!(n.kind(), "try_expression" | "await_expression") {
        let Some(inner) = n.child_by_field_name("expr") else {
            return false;
        };
        n = inner;
    }
    n.kind()
        == if cs {
            "object_creation_expression"
        } else {
            "call_expression"
        }
        && n.named_child(0).is_some_and(|ty| text(ty, s) == name)
}

fn scope(n: Node<'_>) -> Option<Node<'_>> {
    std::iter::successors(n.parent(), |v| v.parent()).find(|v| {
        matches!(
            v.kind(),
            "block" | "statements" | "source_file" | "compilation_unit"
        )
    })
}

// Only use a local initializer in the same lexical block. An intervening
// assignment or member mutation makes the original evidence stale.
pub(super) fn binding<'a>(call: Node<'a>, name: &str, s: &str) -> Option<Node<'a>> {
    let block = scope(call)?;
    let mut found = None;
    for n in nodes(block).take_while(|n| n.start_byte() < call.start_byte()) {
        if matches!(n.kind(), "variable_declarator" | "property_declaration")
            && n.child_by_field_name("name")
                .is_some_and(|v| text(v, s) == name)
            && scope(n) == Some(block)
        {
            found = children(n).last();
        }
        if matches!(n.kind(), "assignment_expression" | "assignment")
            && n.named_child(0)
                .is_some_and(|v| text(v, s).split('.').next() == Some(name))
        {
            found = None;
        }
    }
    found
}

pub(super) fn pages(call: Node<'_>, s: &str, cs: bool) -> State {
    let Some(block) = scope(call) else {
        return State::Unknown;
    };
    for n in children(block).filter(|n| matches!(n.kind(), "foreach_statement" | "for_statement")) {
        let Some(collection) = n.child_by_field_name(if cs { "right" } else { "collection" })
        else {
            continue;
        };
        let seq = if cs {
            if !text(collection, s).ends_with(".Responses") {
                continue;
            }
            collection.named_child(0)
        } else {
            Some(collection)
        };
        let Some(seq) = seq else { continue };
        if seq != call && binding(n, text(seq, s), s) != Some(call) {
            continue;
        }
        if (0..n.child_count() as u32).any(|i| n.child(i).is_some_and(|c| c.kind() == "await"))
            && !nodes(n).any(|v| {
                matches!(
                    v.kind(),
                    "break_statement"
                        | "return_statement"
                        | "throw_statement"
                        | "goto_statement"
                        | "control_transfer_statement"
                )
            })
        {
            return State::UnboundedPaginator;
        }
    }
    State::Unknown
}

pub(super) fn declared_names<'s>(
    root: Node<'_>,
    source: &'s str,
) -> std::collections::BTreeSet<&'s str> {
    nodes(root)
        .filter(|n| {
            matches!(
                n.kind(),
                "class_declaration"
                    | "struct_declaration"
                    | "record_declaration"
                    | "typealias_declaration"
                    | "function_declaration"
                    | "using_directive"
            )
        })
        .filter_map(|n| n.child_by_field_name("name"))
        .map(|n| text(n, source))
        .collect()
}

pub(super) fn request<'a>(
    call: Node<'a>,
    source: &str,
    cs: bool,
    receiver: &str,
    client: &str,
    input: &str,
) -> Option<Node<'a>> {
    let request = args(call, cs)
        .and_then(|args| children(args).next())
        .and_then(|arg| {
            if cs {
                children(arg).last()
            } else if arg
                .child_by_field_name("name")
                .is_some_and(|n| text(n, source) == "input")
            {
                arg.child_by_field_name("value")
            } else {
                None
            }
        });
    request
        .and_then(|r| {
            if matches!(r.kind(), "identifier" | "simple_identifier") {
                binding(call, text(r, source), source)
            } else {
                Some(r)
            }
        })
        .filter(|r| {
            constructed(*r, input, source, cs)
                && binding(call, receiver, source)
                    .is_some_and(|v| constructed(v, client, source, cs))
        })
}
