use super::super::super::facts::{HandlerTarget, MessengerType};
use super::{children, class_spelling, resolve_class, text};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

mod constants;
type Imports = BTreeMap<String, String>;

pub(super) fn is_type(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "class_declaration"
            | "interface_declaration"
            | "trait_declaration"
            | "anonymous_class"
            | "enum_declaration"
    )
}

pub(super) fn record(
    class: Node<'_>,
    namespace: &str,
    source: &str,
    imports: &Imports,
    symbols: &mut super::SubjectSymbols,
) {
    let name = class
        .child_by_field_name("name")
        .map(|name| super::qualified(namespace, text(name, source)))
        .unwrap_or_else(|| format!("@{}", class.start_byte()));
    let resolve = |n| resolve_class(namespace, text(n, source), imports);
    let mut ty = MessengerType {
        start: class.start_byte(),
        line: class.start_position().row + 1,
        interfaces: children(class)
            .filter(|n| {
                n.kind() == "class_interface_clause"
                    || (class.kind() == "interface_declaration" && n.kind() == "base_clause")
            })
            .flat_map(children)
            .map(resolve)
            .collect(),
        is_trait: matches!(class.kind(), "trait_declaration" | "interface_declaration"),
        parent: children(class)
            .find(|n| n.kind() == "base_clause")
            .and_then(|n| children(n).next())
            .map(resolve),
        ..Default::default()
    };
    let targets = |owner, method: Option<&str>| {
        handler_attributes(owner, namespace, source, imports)
            .into_iter()
            .filter_map(|attr| {
                let selected = argument(attr, source, "method", 3).filter(|n| n.kind() != "null");
                // Symfony rejects a method selector on a method attribute.
                if method.is_some() && selected.is_some() {
                    return None;
                }
                if let Some(value) = argument(attr, source, "handles", 2)
                    .map(|n| constants::resolve(class, n, source))
                    .filter(|n| n.kind() != "null")
                {
                    return Some(
                        handles(value, source, namespace, imports)
                            .map_or(HandlerTarget::Unknown, HandlerTarget::Message),
                    );
                }
                Some(match selected {
                    None => HandlerTarget::Method(method.unwrap_or("__invoke").to_owned()),
                    Some(value) => {
                        constants::literal_method(constants::resolve(class, value, source), source)
                            .map_or(HandlerTarget::Unknown, |name| {
                                HandlerTarget::Method(name.to_ascii_lowercase())
                            })
                    }
                })
            })
            .collect()
    };
    ty.registrations = targets(class, None);
    for item in class
        .child_by_field_name("body")
        .into_iter()
        .flat_map(children)
    {
        if item.kind() == "use_declaration" {
            for part in children(item) {
                if part.kind() == "use_list" {
                    for clause in children(part) {
                        alias(clause, source, &resolve, &mut ty);
                    }
                } else {
                    ty.traits.push(resolve(part));
                }
            }
        } else if item.kind() == "method_declaration" {
            if let Some(name) = item.child_by_field_name("name") {
                let key = text(name, source).to_ascii_lowercase();
                let entry = ty.methods.entry(key.clone()).or_default();
                entry.registrations = targets(item, Some(&key));
                parameter(item, source, namespace, imports, &mut entry.messages);
            }
        }
    }
    symbols.messenger.insert(name, ty);
}

fn alias<'a>(
    clause: Node<'a>,
    source: &str,
    resolve: &impl Fn(Node<'a>) -> String,
    ty: &mut MessengerType,
) {
    let mut parts = children(clause);
    let Some(original) = parts.next() else { return };

    let owner = children(original).next().map(resolve);
    let method = children(original).last().unwrap_or(original);
    // An insteadof clause selects a provider under the original name.
    let alias = if clause.kind() == "use_instead_of_clause" {
        method
    } else if let Some(name) = parts.find(|n| n.kind() == "name") {
        name
    } else {
        return;
    };
    ty.aliases.insert(
        text(alias, source).to_ascii_lowercase(),
        (owner, text(method, source).to_ascii_lowercase()),
    );
}

fn handler_attributes<'a>(
    owner: Node<'a>,
    namespace: &str,
    source: &str,
    imports: &Imports,
) -> Vec<Node<'a>> {
    owner
        .child_by_field_name("attributes")
        .into_iter()
        .flat_map(children)
        .flat_map(children)
        .filter(|attr| {
            attr.kind() == "attribute"
                && children(*attr).next().is_some_and(|name| {
                    resolve_class(namespace, text(name, source), imports)
                        == "symfony.component.messenger.attribute.asmessagehandler"
                })
        })
        .collect()
}

fn argument<'a>(attr: Node<'a>, source: &str, key: &str, position: usize) -> Option<Node<'a>> {
    let args = attr.child_by_field_name("parameters")?;
    let (_, arg) = children(args).enumerate().find(|(index, arg)| {
        arg.child_by_field_name("name")
            .map_or(*index == position, |name| text(name, source) == key)
    })?;
    children(arg).last()
}

fn parameter(
    method: Node<'_>,
    source: &str,
    namespace: &str,
    imports: &Imports,
    workers: &mut BTreeSet<String>,
) {
    let Some(ty) = method
        .child_by_field_name("parameters")
        .and_then(|args| children(args).next())
        .and_then(|arg| arg.child_by_field_name("type"))
    else {
        return;
    };
    for name in std::iter::once(ty)
        .chain(children(ty))
        .filter(|n| n.kind() == "named_type")
    {
        workers.insert(class_spelling(namespace, text(name, source), imports));
    }
}

fn handles(value: Node<'_>, source: &str, namespace: &str, imports: &Imports) -> Option<String> {
    match value.kind() {
        "class_constant_access_expression" => {
            let mut parts = children(value);
            let class = parts.next()?;
            if !matches!(class.kind(), "name" | "qualified_name" | "relative_name")
                || !text(parts.next()?, source).eq_ignore_ascii_case("class")
            {
                return None;
            }
            Some(class_spelling(namespace, text(class, source), imports))
        }
        _ => super::phpunit::static_qualified_name(value, source),
    }
}
