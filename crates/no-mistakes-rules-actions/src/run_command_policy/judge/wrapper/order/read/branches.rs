use super::{children, Reader, Runs};
use crate::run_command_policy::judge::wrapper::order::Falls;
use tree_sitter::Node;

impl Reader<'_> {
    /// Each condition runs only after the ones before it failed, and one branch
    /// runs at most.
    pub(super) fn branches(&self, node: Node<'_>) -> Runs {
        let mut clauses = vec![node];
        clauses.extend(children(node).into_iter().filter(|child| is_clause(*child)));
        let mut rest = Runs::none();
        for clause in clauses.into_iter().rev() {
            let mut parts = children(clause);
            parts.retain(|part| !is_clause(*part));
            let then = parts.iter().position(|part| part.kind() == "then");
            let branch = self.sequence(parts.split_off(then.unwrap_or(0)));
            rest = if clause.kind() == "else_clause" {
                branch
            } else {
                let branches = Runs::Branches(vec![(branch, Falls::No), (rest, Falls::No)]);
                Runs::in_turn(vec![self.sequence(parts), branches])
            };
        }
        rest
    }

    pub(super) fn arms(&self, children: Vec<Node<'_>>) -> Runs {
        let (arms, value): (Vec<_>, Vec<_>) = children
            .into_iter()
            .partition(|child| child.kind() == "case_item");
        let last = arms.last().and_then(|arm| arm.child_by_field_name("value"));
        // Without `*`, a value can pass all arms by.
        let complete = last.is_some_and(|value| &self.source[value.byte_range()] == "*");
        let falls = |arm: Node<'_>| match arm.child_by_field_name("fallthrough") {
            Some(end) if &self.source[end.byte_range()] == ";&" => Falls::Next,
            Some(_) => Falls::Later,
            None => Falls::No,
        };
        let mut branches: Vec<_> = arms
            .into_iter()
            .map(|arm| (self.node(arm), falls(arm)))
            .collect();
        if !complete {
            branches.push((Runs::none(), Falls::No));
        }
        Runs::in_turn(vec![self.sequence(value), Runs::Branches(branches)])
    }
}

fn is_clause(node: Node<'_>) -> bool {
    matches!(node.kind(), "elif_clause" | "else_clause")
}
