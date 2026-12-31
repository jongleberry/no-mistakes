use super::{children, inner, subscription, topic, Binding, Node, Scope, Topics};

pub(super) fn records(node: Node<'_>, scope: &Scope<'_>, topics: &mut Topics) -> Option<()> {
    let ty = node.child_by_field_name("type")?;
    let body = node.child_by_field_name("body")?;
    if element_type(ty).is_none() {
        return record(ty, body, scope, topics);
    }
    // Only omitted types inherit from a collection. Explicit composite
    // literals are visited independently by the file walk.
    let mut pending = vec![(ty, body)];
    while let Some((ty, body)) = pending.pop() {
        let Some(element) = element_type(ty) else {
            record(ty, body, scope, topics);
            continue;
        };
        for item in children(body) {
            let value = item.child_by_field_name("value").unwrap_or(item);
            if let Some(literal) = inner(value).filter(|n| n.kind() == "literal_value") {
                pending.push((element, literal));
            }
        }
    }
    Some(())
}

fn element_type(ty: Node<'_>) -> Option<Node<'_>> {
    let element = match ty.kind() {
        "slice_type" | "array_type" | "implicit_length_array_type" => {
            ty.child_by_field_name("element")?
        }
        "map_type" => ty.child_by_field_name("value")?,
        _ => return None,
    };
    if element.kind() == "pointer_type" {
        children(element).next()
    } else {
        Some(element)
    }
}

fn record(ty: Node<'_>, body: Node<'_>, scope: &Scope<'_>, topics: &mut Topics) -> Option<()> {
    let package = scope.lookup(ty.child_by_field_name("package")?);
    let reader = match (package, scope.text(ty.child_by_field_name("name")?)) {
        (Binding::Segment, "ReaderConfig") => true,
        (Binding::Segment, "WriterConfig" | "Message") | (Binding::Franz, "Record") => false,
        _ => return None,
    };
    for item in children(body) {
        let Some(key) = item.child_by_field_name("key") else {
            continue;
        };
        let Some(value) = item.child_by_field_name("value").and_then(inner) else {
            continue;
        };
        match scope.text(key) {
            "Topic" if reader => topics.consumes.extend(topic(value, scope)),
            "Topic" => topics.produces.extend(topic(value, scope)),
            "GroupTopics" if reader => {
                let Some(ty) = value.child_by_field_name("type") else {
                    continue;
                };
                if ty.kind() == "slice_type"
                    && ty
                        .child_by_field_name("element")
                        .is_some_and(|n| scope.text(n) == "string")
                {
                    topics.consumes.extend(
                        children(value.child_by_field_name("body")?)
                            .filter_map(|n| subscription(n, scope)),
                    );
                }
            }
            _ => {}
        }
    }
    Some(())
}
