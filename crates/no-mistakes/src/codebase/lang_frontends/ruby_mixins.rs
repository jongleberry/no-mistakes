use super::{constant_name, nesting, Ancestor, Reads};
use tree_sitter::Node;

pub(in super::super) struct Parent {
    pub(in super::super) scope: Vec<String>,
    pub(in super::super) base: String,
    pub(in super::super) kind: Ancestor,
    pub(in super::super) conditional: bool,
    pub(in super::super) receiver: Option<String>,
}

impl Reads {
    pub(super) fn mixins(&mut self, source: &str, node: Node<'_>) {
        let Some(method) = node.child_by_field_name("method") else {
            return;
        };
        let kind = match &source[method.byte_range()] {
            "include" => Ancestor::Included,
            "prepend" => Ancestor::Prepended,
            // extend changes the singleton class, outside ordinary constant lookup.
            _ => return,
        };
        if node
            .child_by_field_name("receiver")
            .is_some_and(|r| r.kind() != "self")
        {
            return;
        }
        let Some(args) = node.child_by_field_name("arguments") else {
            return;
        };
        let Some((conditional, receiver)) = context(source, node) else {
            return;
        };
        let scope = nesting(source, node);
        // Ruby adds the last argument first, so the first has precedence.
        let start = self.parents.len();
        let mut cursor = args.walk();
        for arg in args.named_children(&mut cursor) {
            let mut pending = vec![(arg, conditional)];
            while let Some((value, optional)) = pending.pop() {
                if value.kind() == "conditional" {
                    for field in ["consequence", "alternative"] {
                        if let Some(branch) = value.child_by_field_name(field) {
                            pending.push((branch, true));
                        }
                    }
                } else if let Some(base) = constant_name(source, value) {
                    self.parents.push(Parent {
                        scope: scope.clone(),
                        base,
                        kind,
                        conditional: optional,
                        receiver: receiver.clone(),
                    });
                } else if !value.is_extra() {
                    self.unresolved_mixin
                        .get_or_insert(value.start_position().row as u32 + 1);
                }
            }
        }
        self.parents[start..].reverse();
    }
}

// Branches preserve self. Ordinary blocks and methods may execute elsewhere.
// A literal class_eval changes the receiver but preserves lexical nesting.
fn context(source: &str, mut node: Node<'_>) -> Option<(bool, Option<String>)> {
    let mut conditional = false;
    let mut receiver = None;
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "class" | "module" => return Some((conditional, receiver)),
            "program" if receiver.is_some() => return Some((conditional, receiver)),
            "body_statement" | "parenthesized_statements" | "block_body" | "begin" => {}
            "if" | "unless" | "if_modifier" | "unless_modifier" | "conditional" | "then"
            | "elsif" | "else" | "case" | "when" => conditional = true,
            "block" | "do_block" => {
                let call = parent.parent()?;
                let method = call.child_by_field_name("method")?;
                if &source[method.byte_range()] != "class_eval" {
                    return None;
                }
                if let Some(target) = call.child_by_field_name("receiver") {
                    if target.kind() != "self" && receiver.is_none() {
                        receiver = Some(constant_name(source, target)?);
                    }
                }
                node = call;
                continue;
            }
            _ => return None,
        }
        node = parent;
    }
    None
}
