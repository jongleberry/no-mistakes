use std::collections::BTreeSet;
use tree_sitter::Node;

// Keep every identifier in qualified or generic bases and alias targets.
// A name collision only widens the command. Missing a base can skip tests.
pub(in crate::codebase) fn collect(node: Node<'_>, source: &str, names: &mut BTreeSet<String>) {
    let mut stack = vec![node];
    while let Some(part) = stack.pop() {
        if matches!(part.kind(), "identifier" | "type_identifier") {
            names.insert(
                source[part.byte_range()]
                    .trim_matches('`')
                    .trim_start_matches('@')
                    .to_owned(),
            );
        }
        stack.extend(part.named_children(&mut part.walk()));
    }
}
