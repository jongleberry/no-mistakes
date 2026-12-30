use super::{children, dispatch, resolve_class, text, SubjectSymbols};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

// An event dispatcher and a message bus both expose dispatch(). Only exclude
// calls whose receiver can be tied to a typed property in the same class.
type Receiver<'a> = (usize, &'a str);

#[derive(Default)]
pub(super) struct Events<'a> {
    properties: BTreeSet<Receiver<'a>>,
    calls: Vec<(Option<Receiver<'a>>, usize, dispatch::Message<'a>)>,
    locals: dispatch::Locals<'a>,
}

impl<'a> Events<'a> {
    pub(super) fn record(
        &mut self,
        node: Node<'_>,
        source: &'a str,
        namespace: &str,
        imports: &BTreeMap<String, String>,
    ) {
        match node.kind() {
            "assignment_expression"
            | "augmented_assignment_expression"
            | "reference_assignment_expression" => {
                self.locals.record(node, source, namespace, imports);
            }
            "property_promotion_parameter" => {
                let Some(ty) = node.child_by_field_name("type") else {
                    return;
                };
                let Some(ty) = dispatcher_type(ty, source) else {
                    return;
                };
                let class = resolve_class(namespace, text(ty, source), imports);
                if matches!(
                    class.as_str(),
                    "symfony.component.eventdispatcher.eventdispatcherinterface"
                        | "symfony.contracts.eventdispatcher.eventdispatcherinterface"
                        | "psr.eventdispatcher.eventdispatcherinterface"
                ) {
                    if let (Some(owner), Some(name)) =
                        (owner(node), node.child_by_field_name("name"))
                    {
                        self.properties
                            .insert((owner, text(name, source).trim_start_matches('$')));
                    }
                }
            }
            "member_call_expression"
            | "nullsafe_member_call_expression"
            | "function_call_expression"
            | "scoped_call_expression" => {
                if let Some(message) = dispatch::message(node, source, namespace, imports) {
                    self.calls.push((
                        property(node, source),
                        node.start_position().row + 1,
                        message,
                    ));
                }
            }
            _ => {}
        }
    }

    pub(super) fn finish(self, symbols: &mut SubjectSymbols) {
        for (receiver, line, message) in self.calls {
            if receiver.is_some_and(|key| self.properties.contains(&key)) {
                continue;
            }
            if let Some(name) = self.locals.resolve(message) {
                symbols.php_dispatches.insert(name);
            } else {
                symbols.unknown_dispatches.insert(line);
            }
        }
    }
}

// A union with a second concrete type could still be a message bus.
fn dispatcher_type<'t>(ty: Node<'t>, source: &str) -> Option<Node<'t>> {
    match ty.kind() {
        "optional_type" => children(ty).next(),
        "union_type" => {
            let mut types = children(ty);
            let first = types.next()?;
            let second = types.next()?;
            if types.next().is_some() {
                return None;
            }
            if text(first, source).eq_ignore_ascii_case("null") {
                Some(second)
            } else {
                text(second, source)
                    .eq_ignore_ascii_case("null")
                    .then_some(first)
            }
        }
        _ => Some(ty),
    }
}

fn property<'a>(node: Node<'_>, source: &'a str) -> Option<Receiver<'a>> {
    let property = node.child_by_field_name("object")?;
    if property.kind() != "member_access_expression"
        || text(property.child_by_field_name("object")?, source) != "$this"
    {
        return None;
    }
    let name = property.child_by_field_name("name")?;
    Some((owner(node)?, text(name, source)))
}

fn owner(mut node: Node<'_>) -> Option<usize> {
    while let Some(parent) = node.parent() {
        if matches!(parent.kind(), "class_declaration" | "anonymous_class") {
            return Some(parent.id());
        }
        node = parent;
    }
    None
}
