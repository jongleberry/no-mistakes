use super::{children, Reader, Runs};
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
            let last = parts.iter().rfind(|part| part.is_named()).copied();
            // `else` has no condition.
            let Some(last) = last else {
                rest = branch;
                continue;
            };
            let condition = self.sequence(parts);
            rest = Runs::Branches {
                test: self.is_test(last, &condition),
                condition: Box::new(condition),
                branches: vec![branch, rest],
            };
        }
        rest
    }

    pub(super) fn arms(&self, children: Vec<Node<'_>>) -> Runs {
        let (arms, value): (Vec<_>, Vec<_>) = children
            .into_iter()
            .partition(|child| child.kind() == "case_item");
        let last = arms.last().and_then(|arm| arm.child_by_field_name("value"));
        let mut branches = self.each(arms);
        // Without `*`, a value can pass all arms by.
        if last.is_none_or(|pattern| &self.source[pattern.byte_range()] != "*") {
            branches.push(Runs::none());
        }
        Runs::Branches {
            condition: Box::new(self.sequence(value)),
            test: true,
            branches,
        }
    }
}

fn is_clause(node: Node<'_>) -> bool {
    matches!(node.kind(), "elif_clause" | "else_clause")
}
