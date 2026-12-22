mod collect;
mod exits;
mod flow;
mod helpers;
use super::syntax::{call, children, selector, text};
use crate::native_retry::{Exit, Path};
use exits::Tail;
use helpers::{carried, declared_in, declares, function, local};
use tree_sitter::Node;

pub(super) fn named_result(n: Node<'_>, s: &str, id: &str) -> bool {
    function(n).is_some_and(|f| {
        f.child_by_field_name("result")
            .is_some_and(|r| declares(r, s, id))
            && !local(f, n, s, id, true)
    })
}

pub(super) fn exhaustion(
    node: Node<'_>,
    s: &str,
    pending: &str,
    forward: Option<(&str, &str)>,
) -> Path {
    let Some(f) = function(node) else {
        return Path::Preserve;
    };
    if f.kind() == "func_literal"
        && !["parameters", "result"]
            .iter()
            .filter_map(|k| f.child_by_field_name(k))
            .any(|v| declares(v, s, pending))
        && !local(f, node, s, pending, false)
    {
        return Path::Preserve;
    }
    let field = forward.map(|(id, key)| format!("{id}.{key}"));
    let mut names = vec![(pending, pending)];
    if let Some(((id, _), field)) = forward.zip(field.as_deref()) {
        names.push((id, field));
    }
    let forwards = names.iter().any(|(id, _)| named_result(node, s, id));
    let mut tails = Vec::new();
    for n in std::iter::successors(Some(node), Node::parent).take_while(|n| *n != f) {
        let label = n
            .parent()
            .filter(|p| p.kind() == "labeled_statement")
            .and_then(|p| p.child_by_field_name("label"))
            .map(|l| text(l, s));
        if n != node && n.kind() == "for_statement" {
            tails.push(Tail::Loop {
                node: n,
                label,
                pending: carried(n, node, s, pending),
                scopes_pending: declared_in(n, node, s, pending),
            });
        } else if n != node
            && matches!(
                n.kind(),
                "expression_switch_statement" | "type_switch_statement" | "select_statement"
            )
        {
            tails.push(Tail::Switch { label });
        }
        if n.parent().is_some_and(|p| p.kind() == "statement_list") {
            let siblings: Vec<_> =
                std::iter::successors(n.next_named_sibling(), Node::next_named_sibling).collect();
            if !siblings.is_empty() {
                tails.push(Tail::Body(siblings));
            }
        }
    }
    exits::Scan {
        f,
        s,
        retry: node,
        names,
        forwards,
        tails,
    }
    .run()
}

// Match expressions to result slots, including grouped named results.
fn returns_error(n: Node<'_>, s: &str) -> bool {
    let Some(result) = function(n).and_then(|f| f.child_by_field_name("result")) else {
        return false;
    };
    let mut values = children(n).flat_map(children);
    let non_nil = |mut v: Node<'_>| {
        while v.kind() == "parenthesized_expression" {
            let Some(inner) = v.named_child(0) else { break };
            v = inner;
        }
        v.kind() != "nil"
    };
    if result.kind() != "parameter_list" {
        return text(result, s) == "error" && values.any(non_nil);
    }
    let slots = children(result).flat_map(|p| {
        let error = p
            .child_by_field_name("type")
            .is_some_and(|t| text(t, s) == "error");
        let width = children(p)
            .filter(|v| v.kind() == "identifier")
            .count()
            .max(1);
        std::iter::repeat_n(error, width)
    });
    slots.zip(values).any(|(error, v)| error && non_nil(v))
}

pub(super) fn exit(n: Node<'_>, s: &str, next: Path) -> Exit {
    if n.kind() == "return_statement" {
        return if returns_error(n, s) {
            Exit::Failure
        } else {
            Exit::Success
        };
    }
    if n.kind() == "expression_statement"
        && call(n).is_some_and(|c| {
            c.child_by_field_name("function")
                .is_some_and(|f| text(f, s) == "panic")
                || matches!(
                    selector(c, s),
                    Some(("log", "Fatal" | "Fatalf" | "Fatalln") | ("os", "Exit"))
                )
        })
    {
        return Exit::Failure;
    }
    Exit::Next(next)
}
