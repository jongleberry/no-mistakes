use super::{
    response::{leftovers, mentions},
    syntax::{children, text},
};
use crate::native_retry::{after, branches, Path};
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
    for n in std::iter::successors(Some(node), Node::parent).take_while(|n| *n != f) {
        if n != node && n.kind() == "for_statement" {
            return Path::Preserve;
        }
        if n.parent().is_some_and(|p| p.kind() == "statement_list") {
            let mut tail = std::iter::successors(n.next_named_sibling(), Node::next_named_sibling);
            if let Some(path) = tail.find_map(|v| uses.statement(v)) {
                return path;
            }
        }
    }
    Path::Discard
}

struct Uses<'a> {
    s: &'a str,
    names: Vec<(&'a str, &'a str)>,
    forwards: bool,
}
impl Uses<'_> {
    fn statement(&self, n: Node<'_>) -> Option<Path> {
        let s = self.s;
        let reads = |v| self.names.iter().any(|(id, _)| mentions(v, s, id));
        match n.kind() {
            "block" | "statement_list" => return children(n).find_map(|c| self.statement(c)),
            "if_statement" => {
                if let Some(path) = self
                    .names
                    .iter()
                    .find_map(|(id, field)| leftovers(n, s, id, field))
                {
                    return Some(path);
                }
                if children(n).take_while(|v| v.kind() != "block").any(reads) {
                    return Some(Path::Preserve);
                }
                let arm = |k: &str| n.child_by_field_name(k).and_then(|v| self.statement(v));
                return branches(arm("consequence"), arm("alternative"));
            }
            "return_statement" if self.forwards && children(n).next().is_none() => {
                return Some(Path::Return)
            }
            "return_statement"
                if self
                    .names
                    .iter()
                    .any(|(id, field)| super::response::forwards(n, s, id, field)) =>
            {
                return Some(Path::Return)
            }
            _ => {}
        }
        after(reads(n), n.kind() == "return_statement")
    }
}
