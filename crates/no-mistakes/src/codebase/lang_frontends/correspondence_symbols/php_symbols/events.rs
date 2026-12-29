use super::{resolve_class, text};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

// An event dispatcher and a message bus both expose dispatch(). Only exclude
// calls whose receiver can be tied to a typed property in the same class.
#[derive(Default)]
pub(super) struct Events<'a> {
    properties: BTreeSet<(usize, &'a str)>,
    calls: Vec<(usize, &'a str, usize)>,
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
            "member_call_expression" => {
                if let Some(call) = dispatch(node, source) {
                    self.calls.push(call);
                }
            }
            _ => {}
        }
    }

    pub(super) fn offsets(self) -> impl Iterator<Item = usize> + 'a {
        self.calls
            .into_iter()
            .filter_map(move |(owner, name, offset)| {
                self.properties.contains(&(owner, name)).then_some(offset)
            })
    }
}

fn dispatch<'a>(node: Node<'_>, source: &'a str) -> Option<(usize, &'a str, usize)> {
    let method = node.child_by_field_name("name")?;
    let property = node.child_by_field_name("object")?;
    if text(method, source) != "dispatch"
        || property.kind() != "member_access_expression"
        || text(property.child_by_field_name("object")?, source) != "$this"
    {
        return None;
    }
    let name = property.child_by_field_name("name")?;
    Some((owner(node)?, text(name, source), method.start_byte()))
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
