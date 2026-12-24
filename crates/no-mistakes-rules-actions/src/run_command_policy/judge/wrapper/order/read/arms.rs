use super::{Reader, Runs};
use tree_sitter::Node;

impl Reader<'_> {
    /// `case`: one arm runs, and the next ones too while an arm ends in `;&` or
    /// `;;&`.
    pub(super) fn arms(&self, nodes: Vec<Node<'_>>) -> Runs {
        let mut subject = Vec::new();
        let mut arms = Vec::new();
        let mut arm = Vec::new();
        // `*` takes every value, so no value passes all arms by.
        let mut complete = false;
        for node in nodes {
            if node.kind() != "case_item" {
                subject.push(self.node(node));
                continue;
            }
            let pattern = node.child_by_field_name("value");
            complete = arm.is_empty()
                && pattern.is_some_and(|pattern| &self.source[pattern.byte_range()] == "*");
            arm.push(self.node(node));
            if node.child_by_field_name("fallthrough").is_none() {
                arms.push((Runs::none(), Runs::in_turn(std::mem::take(&mut arm))));
            }
        }
        if !arm.is_empty() {
            complete = false;
            arms.push((Runs::none(), Runs::in_turn(arm)));
        }
        let last = if complete { arms.pop() } else { None };
        let rest = last.map_or_else(Runs::none, |(_, last)| last);
        subject.push(Runs::Branches(arms, Box::new(rest)));
        Runs::in_turn(subject)
    }
}
