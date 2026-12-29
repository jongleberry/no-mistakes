use super::{children, resolve_class, text};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

// An event dispatcher and a message bus both expose dispatch(). Only exclude
// calls whose receiver can be tied to a typed property in the same class.
type Receiver<'a> = (usize, &'a str);

#[derive(Default)]
pub(super) struct Events<'a> {
    properties: BTreeSet<Receiver<'a>>,
    calls: Vec<(Option<Receiver<'a>>, &'a str)>,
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
            "property_promotion_parameter" => {
                let Some(ty) = node.child_by_field_name("type") else {
                    return;
                };
                let class = resolve_class(
                    namespace,
                    text(ty, source).trim_start_matches('?').trim_start(),
                    imports,
                );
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
                if let Some(message) = message(node, source) {
                    self.calls.push((property(node, source), message));
                }
            }
            _ => {}
        }
    }

    pub(super) fn jobs(self) -> impl Iterator<Item = String> + 'a {
        self.calls.into_iter().filter_map(move |(receiver, name)| {
            if receiver.is_some_and(|key| self.properties.contains(&key)) {
                return None;
            }
            Some(name.replace('\\', "."))
        })
    }
}

// The PHP parser distinguishes executable interpolation from dispatch text
// in documentation strings, and skips comments between the name and arguments.
fn message<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let method = node
        .child_by_field_name("name")
        .or_else(|| node.child_by_field_name("function"))?;
    if text(method, source) != "dispatch" {
        return None;
    }
    let argument = children(node.child_by_field_name("arguments")?).next()?;
    let value = children(argument).next()?;
    if value.kind() != "object_creation_expression" {
        return None;
    }
    let class = children(value).next()?;
    matches!(class.kind(), "name" | "qualified_name").then(|| text(class, source))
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
