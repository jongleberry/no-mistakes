use super::scope::collect_mutations;
use super::types::{Binding, Scope};
use std::collections::BTreeSet;
use tree_sitter::Node;

// An unsupported transfer can skip even a later unconditional assignment.
// Remember written names and command identities until the method ends.
#[derive(Default)]
pub(super) struct Writes {
    names: BTreeSet<String>,
    jumps: std::collections::BTreeMap<String, Scope>,
    creations: BTreeSet<usize>,
}

impl Writes {
    pub(super) fn target(&self, node: Node<'_>, source: &str) -> Option<Scope> {
        if node.kind() != "labeled_statement" {
            return None;
        }
        self.jumps.get(label(node, source)?).cloned()
    }

    pub(super) fn record(&mut self, mut node: Node<'_>, source: &str, state: &Scope) {
        if node.kind() == "goto_statement" {
            if let Some(name) = label(node, source) {
                self.jumps
                    .entry(name.to_owned())
                    .and_modify(|prior| super::branches::join(prior, state))
                    .or_insert_with(|| state.clone());
            }
        }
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

fn label<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let mut cursor = node.walk();
    let name = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "identifier")?;
    source.get(name.byte_range()).map(super::types::clean_ident)
}
