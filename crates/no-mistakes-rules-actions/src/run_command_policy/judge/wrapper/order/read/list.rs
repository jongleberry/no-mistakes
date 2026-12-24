use super::{children, Reader, Runs};
use tree_sitter::Node;

/// Builtins before `&&` that do something and decide nothing.
const PLAIN: &[&str] = &[
    ":", "cd", "echo", "export", "popd", "printf", "pushd", "set", "true",
];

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
        let mut test = !self.is_plain(first);
        let first = self.node(first);
        test &= !self.is_wrapped(&first);
        let last = rest.len().saturating_sub(1);
        let mut parts = Vec::new();
        for (index, (and, node)) in rest.into_iter().enumerate() {
            let runs = self.node(node);
            test |= index < last && !self.is_plain(node) && !self.is_wrapped(&runs);
            parts.push((and, runs));
        }
        Runs::List {
            first: Box::new(first),
            rest: parts,
            test,
        }
    }

    fn is_plain(&self, node: Node<'_>) -> bool {
        let name = node.child_by_field_name("name");
        node.kind() == "command"
            && name.is_some_and(|name| PLAIN.contains(&&self.source[name.byte_range()]))
    }

    /// Whether a wrapped command decides how `runs` ends. It can fail or pass
    /// whatever the rest of the script does.
    pub(super) fn is_wrapped(&self, runs: &Runs) -> bool {
        match runs {
            Runs::Wrapped(..) => true,
            Runs::Call(name, _) => {
                let bodies = self.shell.bodies.borrow();
                let bodies = bodies.get(name);
                bodies.is_some_and(|bodies| bodies.iter().any(|body| self.is_wrapped(body)))
            }
            Runs::InTurn(parts) => parts.iter().any(|part| self.is_wrapped(part)),
            Runs::Subshell(body) => self.is_wrapped(body),
            Runs::Beside(main, others) => {
                self.is_wrapped(main) || others.iter().any(|other| self.is_wrapped(other))
            }
            _ => false,
        }
    }
}
