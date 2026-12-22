use super::super::syntax::{arg, call, children, selector, text};
use super::collect::transfers;
use super::helpers::{has_token, root_ident};
use crate::carriers::{Carriers, Carry};
use crate::go::response::mentions;
use tree_sitter::Node;

// What carries `seed` when `body` reaches the byte `until`.
pub(super) fn flow(body: Node<'_>, until: usize, s: &str, seed: &str) -> Carriers {
    let mut flow = Flow {
        s,
        until,
        skip: None,
        carriers: Carriers::new(seed),
    };
    flow.step(body, true);
    flow.carriers
}

// Whether `value`, read at `until`, holds what `seed` held because of a write
// after the retry loop.
pub(super) fn holds(
    body: Node<'_>,
    retry: Node<'_>,
    until: usize,
    s: &str,
    seed: &str,
    value: Node<'_>,
) -> bool {
    let mut flow = Flow {
        s,
        until,
        skip: Some(retry.start_byte()),
        carriers: Carriers::new(seed),
    };
    flow.step(body, true);
    flow.value(value) != Carry::No
}

struct Flow<'a> {
    s: &'a str,
    until: usize,
    // Writes up to and including the statement here are ignored.
    skip: Option<usize>,
    carriers: Carriers,
}

impl Flow<'_> {
    fn value(&self, node: Node<'_>) -> Carry {
        let yes = |id: &str| self.carriers.of(id) == Carry::Yes;
        if transfers(node, self.s, &yes) {
            Carry::Yes
        } else if self.reads(node) {
            Carry::Maybe
        } else {
            Carry::No
        }
    }

    // A count or a comparison is computed from the items without holding them.
    fn reads(&self, node: Node<'_>) -> bool {
        match node.kind() {
            "identifier" => self.carriers.of(text(node, self.s)) != Carry::No,
            "call_expression"
                if node
                    .child_by_field_name("function")
                    .is_some_and(|f| matches!(text(f, self.s), "len" | "cap")) =>
            {
                false
            }
            "binary_expression"
                if ["==", "!=", "<", ">", "<=", ">="]
                    .iter()
                    .any(|op| has_token(node, op)) =>
            {
                false
            }
            _ => children(node).any(|c| self.reads(c)),
        }
    }

    fn step(&mut self, node: Node<'_>, sure: bool) {
        if node.start_byte() >= self.until {
            return;
        }
        if self.skip == Some(node.start_byte()) && node.kind() == "for_statement" {
            return;
        }
        let finished =
            node.end_byte() < self.until && self.skip.is_none_or(|skip| node.start_byte() > skip);
        match node.kind() {
            "short_var_declaration" | "assignment_statement" if finished => {
                let sides = ["left", "right"].map(|k| node.child_by_field_name(k));
                if let [Some(l), Some(r)] = sides {
                    let compound = node.kind() == "assignment_statement" && !has_token(node, "=");
                    self.write(children(l).collect(), children(r).collect(), compound, sure);
                }
            }
            "var_spec" if finished => {
                let mut cursor = node.walk();
                let names = node.children_by_field_name("name", &mut cursor).collect();
                let values = node.child_by_field_name("value");
                let values = values.map_or_else(Vec::new, |v| children(v).collect());
                self.write(names, values, false, sure);
            }
            "expression_statement" if finished => self.copy_into(node),
            "for_statement" => self.range(node),
            "func_literal" => {}
            kind => {
                let sure = sure && matches!(kind, "block" | "statement_list" | "var_declaration");
                children(node).for_each(|c| self.step(c, sure));
            }
        }
    }

    fn write(&mut self, left: Vec<Node<'_>>, right: Vec<Node<'_>>, compound: bool, sure: bool) {
        let values: Vec<_> = right.iter().map(|r| self.value(*r)).collect();
        for (i, target) in left.iter().enumerate() {
            let paired = left.len() == right.len();
            let value = if paired {
                values.get(i).copied()
            } else {
                values.first().copied()
            }
            .unwrap_or(Carry::No);
            let Some(root) = root_ident(*target, self.s) else {
                continue;
            };
            if compound || target.kind() != "identifier" {
                self.carriers.add(root, value);
            } else {
                let itself = right.iter().any(|r| mentions(*r, self.s, root));
                self.carriers.assign(root, value, itself, sure);
            }
        }
    }

    fn copy_into(&mut self, node: Node<'_>) {
        let Some(c) = call(node) else { return };
        let copies = selector(c, self.s) == Some(("maps", "Copy"))
            || c.child_by_field_name("function")
                .is_some_and(|f| text(f, self.s) == "copy");
        if let (true, Some(to), Some(from)) = (copies, arg(c, 0), arg(c, 1)) {
            if let Some(root) = root_ident(to, self.s) {
                let value = self.value(from);
                self.carriers.add(root, value);
            }
        }
    }

    fn range(&mut self, node: Node<'_>) {
        if let Some(range) = children(node).find(|c| c.kind() == "range_clause") {
            let sides = ["left", "right"].map(|k| range.child_by_field_name(k));
            if let [Some(l), Some(r)] = sides {
                let value = self.value(r);
                for var in children(l).filter_map(|v| root_ident(v, self.s)) {
                    self.carriers.add(var, value);
                }
            }
        }
        if let Some(body) = node.child_by_field_name("body") {
            self.step(body, false);
        }
    }
}
