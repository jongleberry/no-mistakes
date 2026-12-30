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
    let invoke = class
        .child_by_field_name("body")
        .into_iter()
        .flat_map(children)
        .find(|method| {
            method.kind() == "method_declaration"
                && method
                    .child_by_field_name("name")
                    .is_some_and(|name| text(name, source).eq_ignore_ascii_case("__invoke"))
        });
    let mut registered = false;
    for attr in std::iter::once(class)
        .chain(invoke)
        .filter_map(|node| node.child_by_field_name("attributes"))
        .flat_map(children)
        .flat_map(children)
        .filter(|attr| attr.kind() == "attribute")
    {
        let Some(name) = children(attr).next() else {
            continue;
        };
        if resolve_class(namespace, text(name, source), imports)
            != "symfony.component.messenger.attribute.asmessagehandler"
        {
            continue;
        }
        // Each repeated registration has its own override. A missing or dynamic
        // handles argument must leave the parameter available for that registration.
        registered = true;
        if let Some(message) = handles(attr, source, namespace, imports) {
            workers.insert(message);
        } else if let Some(method) = invoke {
            parameter(method, source, namespace, imports, workers);
        }
    }
    if let Some(method) = invoke.filter(|_| !registered) {
        parameter(method, source, namespace, imports, workers);
    }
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
    let argument = children(attr.child_by_field_name("parameters")?).find(|arg| {
        arg.child_by_field_name("name")
            .is_some_and(|key| text(key, source) == "handles")
    })?;
    let value = children(argument).last()?;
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
