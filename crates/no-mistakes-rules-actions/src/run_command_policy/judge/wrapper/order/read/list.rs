use super::{children, Reader, Runs};
use tree_sitter::Node;

impl Reader<'_> {
    /// `a && b || c`, which the grammar nests to the left.
    pub(super) fn list(&self, node: Node<'_>) -> Runs {
        let mut first = node;
        let mut rest = Vec::new();
        while first.kind() == "list" {
            let parts = children(first);
            let (Some(left), Some(right)) = (parts.first(), parts.last()) else {
                break;
            };
            rest.push((parts.iter().any(|part| part.kind() == "&&"), *right));
            first = *left;
        }
        rest.reverse();
        let rest = rest.into_iter().map(|(and, node)| (and, self.node(node)));
        Runs::List(Box::new(self.node(first)), rest.collect())
    }
}
