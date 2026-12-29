use super::{children, qualified, resolve_class, text, Node, SubjectSymbols};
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
