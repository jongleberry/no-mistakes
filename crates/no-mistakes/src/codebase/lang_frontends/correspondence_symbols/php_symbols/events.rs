use super::{children, dispatch, resolve_class, text, SubjectSymbols};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

// An event dispatcher and a message bus both expose dispatch(). Only exclude
// receivers tied to a dispatcher declaration or a known dispatcher constructor.
type Receiver<'a> = (usize, &'a str);

#[derive(Default)]
pub(super) struct Events<'a> {
    dispatchers: BTreeSet<Receiver<'a>>,
    calls: Vec<(dispatch::Message<'a>, usize, dispatch::Message<'a>)>,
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
            "variable_name" => self.locals.record(node, source, namespace, imports),
            "simple_parameter" | "property_promotion_parameter" | "property_declaration" => {
                let Some(ty) = node
                    .child_by_field_name("type")
                    .and_then(|ty| dispatcher_type(ty, source))
                else {
                    return;
                };
                if !is_dispatcher(&resolve_class(namespace, text(ty, source), imports)) {
                    return;
                }
                if let Some(name) = node.child_by_field_name("name") {
                    self.dispatchers.insert(dispatch::local(name, source));
                }
                if node.kind() != "simple_parameter" {
                    if let Some(owner) = owner(node) {
                        let properties = children(node).filter(|n| n.kind() == "property_element");
                        for name in std::iter::once(node)
                            .chain(properties)
                            .filter_map(|n| n.child_by_field_name("name"))
                        {
                            self.dispatchers
                                .insert((owner, text(name, source).trim_start_matches('$')));
                        }
                    }
                }
            }
            "member_call_expression"
            | "nullsafe_member_call_expression"
            | "function_call_expression"
            | "scoped_call_expression" => {
                if let Some(message) = dispatch::message(node, source, namespace, imports) {
                    self.calls.push((
                        node.child_by_field_name("object")
                            .map_or(dispatch::Message::Unknown, |object| {
                                dispatch::read(object, source, namespace, imports)
                            }),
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
            if self.locals.is_event_receiver(&receiver, &self.dispatchers) {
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

pub(super) fn is_dispatcher(class: &str) -> bool {
    matches!(
        class,
        "symfony.component.eventdispatcher.eventdispatcherinterface"
            | "symfony.component.eventdispatcher.eventdispatcher"
            | "symfony.contracts.eventdispatcher.eventdispatcherinterface"
            | "psr.eventdispatcher.eventdispatcherinterface"
    )
}

pub(super) fn property_key<'a>(property: Node<'_>, source: &'a str) -> Option<Receiver<'a>> {
    if text(property.child_by_field_name("object")?, source) != "$this" {
        return None;
    }
    let name = property.child_by_field_name("name")?;
    Some((owner(property)?, text(name, source)))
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
