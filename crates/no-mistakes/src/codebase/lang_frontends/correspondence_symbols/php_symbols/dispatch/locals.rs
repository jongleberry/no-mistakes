use super::{children, read, resolve_class, text, Imports, Local, Message, ENVELOPE};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

#[derive(Default)]
pub(in super::super) struct Locals<'a>(BTreeMap<Local<'a>, Option<(usize, Message<'a>)>>);

impl<'a> Locals<'a> {
    pub(in super::super) fn record(
        &mut self,
        node: Node<'_>,
        source: &'a str,
        namespace: &str,
        imports: &Imports,
    ) {
        let Some(parent) = node.parent() else { return };
        // Only a standalone assignment in the scope's outer block is definite.
        // Other bindings invalidate the name regardless of traversal order.
        let value = match parent.kind() {
            "assignment_expression" | "augmented_assignment_expression" => {
                if parent.child_by_field_name("left") != Some(node) {
                    return;
                }
                parent
                    .child_by_field_name("right")
                    .filter(|_| parent.kind() == "assignment_expression" && definite(parent))
                    .map(|right| (parent.end_byte(), read(right, source, namespace, imports)))
            }
            "simple_parameter"
            | "variadic_parameter"
            | "property_promotion_parameter"
            | "foreach_statement"
            | "pair"
            | "list_literal"
            | "global_declaration"
            | "static_variable_declaration"
            | "catch_clause"
            | "by_ref"
            | "reference_assignment_expression"
            | "update_expression"
            | "unset_statement"
            | "anonymous_function_use_clause" => None,
            "argument" if may_rebind(parent, source, namespace, imports) => None,
            _ => return,
        };
        self.0
            .entry(local(node, source))
            .and_modify(|v| *v = None)
            .or_insert(value);
    }

    pub(in super::super) fn is_event_receiver<'b>(
        &'b self,
        mut value: &'b Message<'a>,
        declared: &BTreeSet<Local<'a>>,
    ) -> bool {
        loop {
            match value {
                Message::Job {
                    name,
                    envelope: false,
                } => return super::super::events::is_dispatcher(&name.to_ascii_lowercase()),
                Message::Property(key) => return declared.contains(key),
                Message::Variable {
                    key,
                    pos,
                    needs_envelope: false,
                    wrapped: false,
                } => {
                    if declared.contains(key) {
                        return true;
                    }
                    let Some(Some((end, init))) = self.0.get(key) else {
                        return false;
                    };
                    if end > pos {
                        return false;
                    }
                    value = init;
                }
                _ => return false,
            }
        }
    }

    pub(in super::super) fn resolve(&self, message: Message<'a>) -> Option<String> {
        let mut current = &message;
        let mut require_envelope = false;
        loop {
            match current {
                Message::Job { name, envelope } => {
                    return (!require_envelope || *envelope).then(|| name.clone())
                }
                Message::Variable {
                    key,
                    pos,
                    needs_envelope,
                    wrapped,
                } => {
                    // Each initializer ends before its use, so aliases cannot cycle.
                    let (end, value) = self.0.get(key)?.as_ref()?;
                    if end > pos {
                        return None;
                    }
                    require_envelope = *needs_envelope || (require_envelope && !wrapped);
                    current = value;
                }
                Message::Unknown | Message::Property(_) => return None,
            }
        }
    }
}

fn definite(node: Node<'_>) -> bool {
    let Some(statement) = node.parent().filter(|n| n.kind() == "expression_statement") else {
        return false;
    };
    let Some(block) = statement.parent() else {
        return false;
    };
    block.kind() == "program"
        || (block.kind() == "compound_statement"
            && block
                .parent()
                .is_some_and(|n| is_scope(n) || n.kind() == "namespace_definition"))
}

// PHP can pass a plain argument by reference without an ampersand at the call site.
fn may_rebind(arg: Node<'_>, source: &str, namespace: &str, imports: &Imports) -> bool {
    if arg.child_by_field_name("reference_modifier").is_some() {
        return true;
    }
    let Some(call) = arg.parent().and_then(|args| args.parent()) else {
        return true;
    };
    let name = call
        .child_by_field_name("name")
        .or_else(|| call.child_by_field_name("function"))
        .map(|n| text(n, source));
    if name.and_then(|n| n.rsplit('\\').next()) == Some("dispatch") {
        return false;
    }
    let class = match call.kind() {
        "object_creation_expression" => children(call).next(),
        "scoped_call_expression" if name.is_some_and(|n| n.eq_ignore_ascii_case("wrap")) => {
            call.child_by_field_name("scope")
        }
        _ => None,
    };
    !class.is_some_and(|n| resolve_class(namespace, text(n, source), imports) == ENVELOPE)
}

fn is_scope(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "method_declaration" | "function_definition" | "anonymous_function" | "arrow_function"
    )
}

pub(in super::super) fn local<'a>(node: Node<'_>, source: &'a str) -> Local<'a> {
    let owner = std::iter::successors(node.parent(), |n| n.parent()).find(|n| is_scope(*n));
    (owner.map_or(0, |n| n.id()), text(node, source))
}
