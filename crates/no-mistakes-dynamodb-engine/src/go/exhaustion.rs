use super::{
    response::{mentions, nonempty},
    syntax::{call, children, selector, text},
};
use crate::native_retry::{after, branches, Exit, Path};
use tree_sitter::Node;

fn function(node: Node<'_>) -> Option<Node<'_>> {
    std::iter::successors(node.parent(), Node::parent).find(|n| {
        matches!(
            n.kind(),
            "function_declaration" | "method_declaration" | "func_literal"
        )
    })
}

// A bare return forwards the named result only if the loop writes that binding.
fn declares(n: Node<'_>, s: &str, id: &str) -> bool {
    children(n).any(|p| children(p).any(|v| v.kind() == "identifier" && text(v, s) == id))
}

fn local(f: Node<'_>, node: Node<'_>, s: &str, id: &str, named: bool) -> bool {
    super::syntax::executable(f, true)
        .take_while(|v| v.start_byte() < node.start_byte())
        .filter(|v| super::scope_end(*v) >= node.end_byte())
        // In the function block, a short declaration reuses the result.
        .filter(|n| !named || n.parent().and_then(|p| p.parent()) != f.child_by_field_name("body"))
        .any(|n| match n.kind() {
            "short_var_declaration" => n
                .child_by_field_name("left")
                .is_some_and(|v| mentions(v, s, id)),
            "var_spec" => children(n).any(|v| v.kind() == "identifier" && text(v, s) == id),
            _ => false,
        })
}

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
    let uses = Uses { s, names, forwards };
    let mut tail = Vec::new();
    for n in std::iter::successors(Some(node), Node::parent).take_while(|n| *n != f) {
        if n != node && n.kind() == "for_statement" {
            return Path::Preserve;
        }
        if n.parent().is_some_and(|p| p.kind() == "statement_list") {
            tail.extend(std::iter::successors(
                n.next_named_sibling(),
                Node::next_named_sibling,
            ));
        }
    }
    uses.block(tail, after(false, Exit::Success))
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

struct Uses<'a> {
    s: &'a str,
    names: Vec<(&'a str, &'a str)>,
    forwards: bool,
}
impl Uses<'_> {
    fn block(&self, body: Vec<Node<'_>>, next: Path) -> Path {
        body.into_iter()
            .rev()
            .fold(next, |next, n| self.statement(n, next))
    }
    fn statement(&self, n: Node<'_>, next: Path) -> Path {
        let s = self.s;
        let reads = |v| self.names.iter().any(|(id, _)| mentions(v, s, id));
        match n.kind() {
            "block" | "statement_list" => return self.block(children(n).collect(), next),
            "if_statement" => {
                let arm = |k: &str| {
                    n.child_by_field_name(k)
                        .map_or(next, |v| self.statement(v, next))
                };
                if self.names.iter().any(|(_, field)| nonempty(n, s, field)) {
                    return arm("consequence");
                }
                if children(n).take_while(|v| v.kind() != "block").any(reads) {
                    return Path::Preserve;
                }
                return branches(arm("consequence"), arm("alternative"));
            }
            "return_statement" if self.forwards && children(n).next().is_none() => {
                return Path::Return
            }
            "return_statement"
                if self
                    .names
                    .iter()
                    .any(|(id, field)| super::response::forwards(n, s, id, field)) =>
            {
                return Path::Return
            }
            _ => {}
        }
        after(reads(n), exit(n, s, next))
    }
}
