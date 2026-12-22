use super::scope::collect_mutations;
use super::types::{Binding, Scope};
use std::collections::BTreeSet;
use tree_sitter::Node;

// An unsupported transfer can skip even a later unconditional assignment.
// Remember written names and command identities until the method ends.
#[derive(Default)]
pub(super) struct Writes {
    names: BTreeSet<String>,
    creations: BTreeSet<usize>,
}

impl Writes {
    pub(super) fn record(&mut self, mut node: Node<'_>, source: &str) {
        while let Some(parent) = node.parent() {
            if matches!(
                parent.kind(),
                "method_declaration"
                    | "constructor_declaration"
                    | "accessor_declaration"
                    | "local_function_statement"
                    | "lambda_expression"
                    | "anonymous_method_expression"
            ) {
                break;
            }
            node = parent;
        }
        let mut changed = BTreeSet::new();
        collect_mutations(node, source, &mut self.names, &mut changed);
        self.names.extend(changed);
    }

    pub(super) fn invalidate(&mut self, scope: &mut Scope) {
        if self.names.is_empty() {
            return;
        }
        for name in &self.names {
            if let Some(Binding::Command(cmd)) = scope.get(name).map(|entry| &entry.binding) {
                self.creations.insert(cmd.creation);
            }
        }
        for entry in scope.values_mut() {
            if let Binding::Command(cmd) = &mut entry.binding {
                if self.creations.contains(&cmd.creation) {
                    cmd.sql = vec![None];
                }
            }
        }
    }
}
