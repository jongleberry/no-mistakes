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
        let runs = self.node(first);
        let mut test = self.is_test(first, &runs);
        let last = rest.len().saturating_sub(1);
        let mut parts = Vec::new();
        for (index, (and, node)) in rest.into_iter().enumerate() {
            let runs = self.node(node);
            test |= index < last && self.is_test(node, &runs);
            parts.push((and, runs));
        }
        Runs::List {
            first: Box::new(runs),
            rest: parts,
            test,
        }
    }

    /// Whether the script decides how `node` ends, and not a wrapped command.
    pub(super) fn is_test(&self, node: Node<'_>, runs: &Runs) -> bool {
        let last = children(node).pop();
        match (node.kind(), last) {
            ("negated_command", Some(command)) => self.is_test(command, runs),
            ("test_command", _) => true,
            ("command", _) => {
                let name = node.child_by_field_name("name");
                let name = name.map_or("", |name| &self.source[name.byte_range()]);
                name == "test" || !(PLAIN.contains(&name) || self.is_wrapped(runs))
            }
            _ => !self.is_wrapped(runs),
        }
    }

    /// Whether a wrapped command decides how `runs` ends. It can fail or pass
    /// whatever the rest of the script does.
    pub(super) fn is_wrapped(&self, runs: &Runs) -> bool {
        match runs {
            Runs::Wrapped(..) => true,
            Runs::Call(name, _) => {
                let bodies = self.shell.bodies.borrow();
                bodies.get(name).is_some_and(|body| self.is_wrapped(body))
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
