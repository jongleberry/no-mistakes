use super::super::ancestors;
use super::{
    children, class_spelling, qualified, resolve_class, spelling, text, Node, SubjectSymbols,
};
use std::collections::BTreeMap;

pub(super) fn record(
    class: Node<'_>,
    namespace: &str,
    source: &str,
    imports: &BTreeMap<String, String>,
    symbols: &mut SubjectSymbols,
) {
    let Some(name) = class.child_by_field_name("name") else {
        return;
    };
    let name = text(name, source);
    let resolve = |node| resolve_class(namespace, text(node, source), imports);
    let interfaces = children(class)
        .filter(|node| node.kind() == "class_interface_clause")
        .flat_map(children);
    if interfaces.map(resolve).any(|interface| {
        matches!(
            interface.as_str(),
            "illuminate.contracts.queue.shouldqueue"
                | "illuminate.contracts.queue.shouldqueueaftercommit"
        )
    }) {
        let job = if namespace.is_empty() {
            name.to_owned()
        } else {
            format!("{namespace}.{name}")
        };
        symbols.laravel_workers.push(job);
    }
    let traits = class
        .child_by_field_name("body")
        .into_iter()
        .flat_map(children)
        .filter(|node| node.kind() == "use_declaration")
        .flat_map(children);
    if traits
        .map(resolve)
        .any(|target| target == "illuminate.foundation.events.dispatchable")
    {
        symbols.laravel_events.insert(qualified(namespace, name));
    }
}

pub(super) fn dispatch(
    call: Node<'_>,
    source: &str,
    namespace: &str,
    imports: &BTreeMap<String, String>,
) -> Option<String> {
    let method = call.child_by_field_name("name")?;
    if method.kind() != "name" || !text(method, source).eq_ignore_ascii_case("dispatch") {
        return None;
    }
    let scope = call.child_by_field_name("scope")?;
    let raw = text(scope, source);
    match scope.kind() {
        "name" | "qualified_name" | "relative_name" => {
            Some(class_spelling(namespace, raw, imports))
        }
        "relative_scope"
            if raw.eq_ignore_ascii_case("self") || raw.eq_ignore_ascii_case("static") =>
        {
            let owner = ancestors(call).find(|node| {
                matches!(
                    node.kind(),
                    "class_declaration"
                        | "anonymous_class"
                        | "trait_declaration"
                        | "enum_declaration"
                )
            })?;
            // Only a concrete named class supplies a job identity. Both `self::` and
            // `static::` forward late static binding into `Dispatchable::dispatch()`,
            // so skip abstract classes and non-class owners rather than guessing a subclass.
            if owner.kind() != "class_declaration"
                || children(owner).any(|child| child.kind() == "abstract_modifier")
            {
                return None;
            }
            Some(spelling(
                namespace,
                text(owner.child_by_field_name("name")?, source),
            ))
        }
        _ => None,
    }
}
