use super::kafka::Topics;
use super::kafka_go_imports::{Binding, Scope};
use super::kafka_topic_text::{go_raw_topic, static_topic, DollarScope};
use tree_sitter::Node;

#[path = "kafka_go_record_types.rs"]
mod record_types;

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
    let start = topics.consumes.len();
    match node.kind() {
        "composite_literal" => {
            record_types::records(node, scope, topics);
        }
        "call_expression" => {
            call(node, scope, topics);
        }
        "parameter_declaration" | "range_clause" => {
            bind(node, scope);
        }
        _ => {}
    }
    for topic in &topics.consumes[start..] {
        topics
            .consumer_lines
            .entry(topic.clone())
            .or_insert_with(|| node.start_position().row + 1);
    }
}

// Go local names enter scope at the end of the declaration.
pub(super) fn finish(node: Node<'_>, scope: &mut Scope<'_>) {
    if matches!(node.kind(), "var_spec" | "short_var_declaration") {
        bind(node, scope);
    }
}

fn bind(node: Node<'_>, scope: &mut Scope<'_>) {
    let mut cursor = node.walk();
    let left = node
        .child_by_field_name("left")
        .into_iter()
        .flat_map(children);
    let names = node.children_by_field_name("name", &mut cursor).chain(left);
    let ty = node
        .child_by_field_name("type")
        .map(|n| receiver_type(n, scope, Binding::Other));
    let value = node
        .child_by_field_name("right")
        .or_else(|| node.child_by_field_name("value"));
    let bindings = names
        .enumerate()
        .map(|(index, name)| {
            let kind = ty
                .or_else(|| constructor(children(value?).nth(index)?, scope))
                .unwrap_or(Binding::Unknown);
            (scope.text(name), kind)
        })
        .collect::<Vec<_>>();
    scope.bindings.extend(bindings);
}

pub(super) fn receiver_type(mut ty: Node<'_>, scope: &Scope<'_>, unverified: Binding) -> Binding {
    if ty.kind() == "pointer_type" {
        let Some(inner) = ty.named_child(0) else {
            return Binding::Unknown;
        };
        ty = inner;
    }
    if ty.kind() == "type_identifier" {
        return scope
            .fields
            .and_then(|fields| fields.binding(scope.text(ty)))
            .unwrap_or(Binding::Unknown);
    }
    let Some(package) = ty.child_by_field_name("package") else {
        return Binding::Unknown;
    };
    let name = ty.child_by_field_name("name").map(|n| scope.text(n));
    match (scope.lookup(package), name) {
        (Binding::Confluent, Some("Consumer")) => Binding::Consumer,
        (Binding::Nats, Some("Conn")) => Binding::Other,
        _ => unverified,
    }
}

fn constructor(value: Node<'_>, scope: &Scope<'_>) -> Option<Binding> {
    if value.kind() == "identifier" {
        return Some(scope.lookup(value));
    }
    let literal = if value.kind() == "unary_expression"
        && scope.text(value.child_by_field_name("operator")?) == "&"
    {
        value.child_by_field_name("operand")?
    } else {
        value
    };
    if literal.kind() == "composite_literal" {
        let ty = literal.child_by_field_name("type")?;
        return scope.fields?.binding(scope.text(ty));
    }
    let function = value.child_by_field_name("function")?;
    let operand = function.child_by_field_name("operand")?;
    let field = function.child_by_field_name("field")?;
    match (scope.lookup(operand), scope.text(field)) {
        (Binding::Confluent, "NewConsumer") => Some(Binding::Consumer),
        _ => None,
    }
}

fn subscriber(operand: Node<'_>, scope: &Scope<'_>) -> Option<Binding> {
    if operand.kind() == "selector_expression" {
        let owner = operand.child_by_field_name("operand")?;
        if let Binding::Struct(id) = scope.lookup(owner) {
            let fields = scope.fields?;
            let field = operand.child_by_field_name("field")?;
            return (fields.confluent || scope.confluent)
                .then(|| fields.field(id, scope.text(field)));
        }
    }
    scope.confluent.then(|| scope.lookup(operand))
}

fn call(node: Node<'_>, scope: &Scope<'_>, topics: &mut Topics) -> Option<()> {
    let function = node.child_by_field_name("function")?;
    let operand = function.child_by_field_name("operand")?;
    let field = function.child_by_field_name("field")?;
    let mut args = children(node.child_by_field_name("arguments")?);
    match scope.text(field) {
        "DefaultProduceTopic" if scope.lookup(operand) == Binding::Franz => {
            topics.produces.extend(topic(args.next()?, scope));
        }
        "ConsumeTopics" if scope.lookup(operand) == Binding::Franz => {
            topics
                .consumes
                .extend(args.filter_map(|n| subscription(n, scope)));
        }
        "Subscribe" => {
            let name = subscription(args.next()?, scope)?;
            match subscriber(operand, scope)? {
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
