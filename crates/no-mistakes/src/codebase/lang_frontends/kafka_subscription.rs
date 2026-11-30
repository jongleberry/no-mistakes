use super::{kafka::KafkaFile, kafka_named_produce, kafka_ruby_keywords, kafka_string_literals};
use tree_sitter::Node;

pub(super) fn collect(call: Node<'_>, source: &str, file: KafkaFile, topics: &mut Vec<String>) {
    let method = match file {
        KafkaFile::Ruby if call.kind() == "call" => call.child_by_field_name("method"),
        KafkaFile::Dart if matches!(call.kind(), "call_expression" | "cascade_call_expression") => {
            call.child_by_field_name("function")
                .unwrap_or(call)
                .child_by_field_name("property")
        }
        _ => return,
    };
    let Some(args) = subscription_arguments(call, method, source) else {
        return;
    };
    if !source[args.byte_range()].contains('\\') {
        return;
    }
    let mut cursor = args.walk();
    let mut arguments = args
        .named_children(&mut cursor)
        .filter(|arg| !arg.is_extra());
    let Some(first) = arguments.next() else {
        return;
    };
    match (file, first.kind()) {
        (KafkaFile::Ruby, "string") => {
            topics.extend(kafka_string_literals::topic(first, source, file));
        }
        (KafkaFile::Ruby, "hash") => topics.extend(kafka_ruby_keywords::topic(&[first], source)),
        (KafkaFile::Ruby, "array") | (KafkaFile::Dart, "list_literal") => {
            let mut cursor = first.walk();
            let kind = if matches!(file, KafkaFile::Ruby) {
                "string"
            } else {
                "string_literal"
            };
            topics.extend(
                first
                    .named_children(&mut cursor)
                    .filter(|value| value.kind() == kind)
                    .filter_map(|value| kafka_string_literals::topic(value, source, file)),
            );
        }
        (KafkaFile::Dart, "set_or_map_literal") => {
            topics.extend(kafka_named_produce::dart_map_topic(first, source));
        }
        _ => {}
    }
}

pub(super) fn collect_rust(call: Node<'_>, source: &str, topics: &mut Vec<String>) {
    let Some(function) = call.child_by_field_name("function") else {
        return;
    };
    let method = function
        .child_by_field_name("field")
        .or_else(|| (function.kind() == "identifier").then_some(function));
    let Some(args) = subscription_arguments(call, method, source) else {
        return;
    };
    let mut cursor = args.walk();
    let Some(first) = args.named_children(&mut cursor).find(|arg| !arg.is_extra()) else {
        return;
    };
    let borrowed = first.kind() == "reference_expression";
    let array = if borrowed {
        first.child_by_field_name("value")
    } else {
        Some(first)
    };
    let Some(array) = array.filter(|value| value.kind() == "array_expression") else {
        return;
    };
    let mut cursor = array.walk();
    topics.extend(
        array
            .named_children(&mut cursor)
            .filter(|value| source[value.byte_range()].contains('\\'))
            .filter_map(|value| super::kafka_rust_records::literal_topic(value, source))
            .filter(|topic| !borrowed || !topic.starts_with('^') && !topic.contains('*')),
    );
}

fn subscription_arguments<'tree>(
    call: Node<'tree>,
    method: Option<Node<'tree>>,
    source: &str,
) -> Option<Node<'tree>> {
    (source.get(method?.byte_range())? == "subscribe")
        .then(|| call.child_by_field_name("arguments"))
        .flatten()
}
