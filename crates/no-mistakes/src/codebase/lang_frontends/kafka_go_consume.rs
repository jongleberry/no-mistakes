use super::kafka::Topics;
use super::kafka_go_imports::{Binding, Scope};
use super::kafka_topic_text::{go_raw_topic, static_topic, DollarScope};
use tree_sitter::Node;

fn children(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..node.named_child_count())
        .filter_map(move |i| node.named_child(u32::try_from(i).ok()?))
        .filter(|n| !n.is_extra())
}

fn inner(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind() == "literal_element" {
        node.named_child(0)
    } else {
        Some(node)
    }
}

fn topic(node: Node<'_>, scope: &Scope<'_>) -> Option<String> {
    let node = inner(node)?;
    match node.kind() {
        "raw_string_literal" => go_raw_topic(scope.text(node)),
        "interpreted_string_literal" => static_topic(scope.text(node), DollarScope::None),
        _ => None,
    }
}

fn subscription(node: Node<'_>, scope: &Scope<'_>) -> Option<String> {
    topic(node, scope).filter(|t| !t.starts_with('^') && !t.contains('*'))
}

pub(super) fn visit(node: Node<'_>, scope: &mut Scope<'_>, topics: &mut Topics) {
    match node.kind() {
        "composite_literal" => {
            record(node, scope, topics);
        }
        "call_expression" => {
            call(node, scope, topics);
        }
        "parameter_declaration" | "var_spec" | "short_var_declaration" | "range_clause" => {
            bind(node, scope);
        }
        _ => {}
    }
}

fn bind(node: Node<'_>, scope: &mut Scope<'_>) {
    let mut cursor = node.walk();
    let mut names = node
        .children_by_field_name("name", &mut cursor)
        .collect::<Vec<_>>();
    if let Some(left) = node.child_by_field_name("left") {
        names.extend(children(left));
    }
    let ty = node
        .child_by_field_name("type")
        .map(|n| receiver_type(n, scope));
    let value = node
        .child_by_field_name("right")
        .or_else(|| node.child_by_field_name("value"));
    for (index, name) in names.into_iter().enumerate() {
        let kind = ty
            .or_else(|| constructor(children(value?).nth(index)?, scope))
            .unwrap_or(Binding::Unknown);
        scope.bindings.push((scope.text(name), kind));
    }
}

fn receiver_type(mut ty: Node<'_>, scope: &Scope<'_>) -> Binding {
    if ty.kind() == "pointer_type" {
        let Some(inner) = ty.named_child(0) else {
            return Binding::Unknown;
        };
        ty = inner;
    }
    let Some(package) = ty.child_by_field_name("package") else {
        return Binding::Unknown;
    };
    if scope.lookup(package) == Binding::Confluent
        && ty
            .child_by_field_name("name")
            .is_some_and(|name| scope.text(name) == "Consumer")
    {
        Binding::Consumer
    } else {
        Binding::Other
    }
}

fn constructor(value: Node<'_>, scope: &Scope<'_>) -> Option<Binding> {
    if value.kind() == "identifier" {
        return Some(scope.lookup(value));
    }
    let function = value.child_by_field_name("function")?;
    let operand = function.child_by_field_name("operand")?;
    let field = function.child_by_field_name("field")?;
    match (scope.lookup(operand), scope.text(field)) {
        (Binding::Confluent, "NewConsumer") => Some(Binding::Consumer),
        _ => None,
    }
}

fn call(node: Node<'_>, scope: &Scope<'_>, topics: &mut Topics) -> Option<()> {
    let function = node.child_by_field_name("function")?;
    let operand = function.child_by_field_name("operand")?;
    let field = function.child_by_field_name("field")?;
    let mut args = children(node.child_by_field_name("arguments")?);
    match scope.text(field) {
        "ConsumeTopics" if scope.lookup(operand) == Binding::Franz => {
            topics
                .consumes
                .extend(args.filter_map(|n| subscription(n, scope)));
        }
        "Subscribe" if scope.confluent => {
            let name = subscription(args.next()?, scope)?;
            match scope.lookup(operand) {
                Binding::Consumer => topics.consumes.push(name),
                Binding::Other => {}
                _ => topics
                    .unresolved
                    .push((node.start_position().row + 1, name)),
            }
        }
        _ => {}
    }
    Some(())
}

fn record(node: Node<'_>, scope: &Scope<'_>, topics: &mut Topics) -> Option<()> {
    let ty = node.child_by_field_name("type")?;
    let package = scope.lookup(ty.child_by_field_name("package")?);
    let reader = match (package, scope.text(ty.child_by_field_name("name")?)) {
        (Binding::Segment, "ReaderConfig") => true,
        (Binding::Segment, "WriterConfig" | "Message") | (Binding::Franz, "Record") => false,
        _ => return None,
    };
    for item in children(node.child_by_field_name("body")?) {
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
