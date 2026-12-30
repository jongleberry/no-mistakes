use super::{children, class_spelling, resolve_class, text};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

type Imports = BTreeMap<String, String>;

pub(super) fn record(
    class: Node<'_>,
    namespace: &str,
    source: &str,
    imports: &Imports,
    workers: &mut BTreeSet<String>,
) {
    let methods: Vec<_> = class
        .child_by_field_name("body")
        .into_iter()
        .flat_map(children)
        .filter(|node| node.kind() == "method_declaration")
        .collect();
    let find = |name: &str| {
        methods.iter().copied().find(|method| {
            method
                .child_by_field_name("name")
                .is_some_and(|n| text(n, source).eq_ignore_ascii_case(name))
        })
    };
    let mut registered = false;
    for owner in std::iter::once(class).chain(methods.iter().copied()) {
        for attr in handler_attributes(owner, namespace, source, imports) {
            // An explicit registration disables implicit __invoke discovery even
            // when its chosen method cannot be resolved in this class.
            registered = true;
            let selected = argument(attr, source, "method", 3).filter(|n| n.kind() != "null");
            let method = match (owner == class, selected) {
                (false, None) => Some(owner),
                // Symfony rejects a method selector on a method attribute.
                (false, Some(_)) => continue,
                (true, None) => find("__invoke"),
                (true, Some(value)) => {
                    let Some(method) = literal_method(value, source).and_then(find) else {
                        continue;
                    };
                    Some(method)
                }
            };
            if let Some(message) = handles(attr, source, namespace, imports) {
                workers.insert(message);
            } else if let Some(method) = method {
                parameter(method, source, namespace, imports, workers);
            }
        }
    }
    if !registered {
        if let Some(method) = find("__invoke") {
            parameter(method, source, namespace, imports, workers);
        }
    }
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

fn literal_method<'a>(value: Node<'_>, source: &'a str) -> Option<&'a str> {
    let quote = match value.kind() {
        "string" => '\'',
        "encapsed_string" => '"',
        _ => return None,
    };
    text(value, source).strip_prefix(quote)?.strip_suffix(quote)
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

fn handles(attr: Node<'_>, source: &str, namespace: &str, imports: &Imports) -> Option<String> {
    let value = argument(attr, source, "handles", 2)?;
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
