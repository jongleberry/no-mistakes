use super::kafka::KafkaFile;
use super::kafka_topic_text::static_topic;
use tree_sitter::{Node, Parser};

type CallArguments = for<'tree> fn(Node<'tree>, &str) -> Option<Node<'tree>>;

pub(super) fn produce_topics(source: &str, file: KafkaFile) -> Vec<String> {
    let (language, arguments): (_, CallArguments) = match file {
        KafkaFile::Ruby => (tree_sitter_ruby::LANGUAGE, ruby_arguments),
        KafkaFile::Dart => (tree_sitter_dart::LANGUAGE, dart_arguments),
        _ => return Vec::new(),
    };
    let mut parser = Parser::new();
    parser
        .set_language(&language.into())
        .expect("compatible grammar");
    let Some(tree) = parser.parse(source, None) else {
        return Vec::new();
    };
    let mut values = Vec::new();
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        if let Some(args) = arguments(node, source) {
            collect_arguments(&mut values, args, source, file);
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    values
}

fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    &source[node.byte_range()]
}

fn ruby_arguments<'tree>(node: Node<'tree>, source: &str) -> Option<Node<'tree>> {
    if node.kind() != "call" {
        return None;
    }
    node.child_by_field_name("receiver")?;
    (text(node.child_by_field_name("method")?, source) == "produce")
        .then(|| node.child_by_field_name("arguments"))
        .flatten()
}

fn dart_arguments<'tree>(node: Node<'tree>, source: &str) -> Option<Node<'tree>> {
    let callee = match node.kind() {
        "call_expression" => node.child_by_field_name("function")?,
        "cascade_call_expression" => node,
        _ => return None,
    };
    (text(callee.child_by_field_name("property")?, source) == "produce")
        .then(|| node.child_by_field_name("arguments"))
        .flatten()
}

fn collect_arguments(values: &mut Vec<String>, args: Node<'_>, source: &str, file: KafkaFile) {
    let mut cursor = args.walk();
    let mut arguments = args
        .named_children(&mut cursor)
        .filter(|node| !node.is_extra())
        .peekable();
    while let Some(arg) = arguments.next() {
        if matches!(arg.kind(), "hash" | "set_or_map_literal") && arguments.peek().is_none() {
            let mut cursor = arg.walk();
            values.extend(
                arg.named_children(&mut cursor)
                    .filter_map(|pair| topic(pair, source, file)),
            );
        } else if let Some(topic) = topic(arg, source, file) {
            values.push(topic);
        }
    }
}

fn topic(node: Node<'_>, source: &str, file: KafkaFile) -> Option<String> {
    let (key, value) = match node.kind() {
        "pair" | "map_element" => (
            node.child_by_field_name("key")?,
            node.child_by_field_name("value")?,
        ),
        "named_argument" => {
            let mut cursor = node.walk();
            let mut parts = node
                .named_children(&mut cursor)
                .filter(|part| !part.is_extra());
            (parts.next()?.named_child(0)?, parts.next()?)
        }
        _ => return None,
    };
    let key_text = text(key, source);
    let dart_string_key = matches!(file, KafkaFile::Dart) && key.kind() == "string_literal";
    let topic_key = key_text == "topic"
        || (dart_string_key
            && static_topic(key_text, file.dollar_scope()).as_deref() == Some("topic"));
    if !topic_key || value.has_error() || !matches!(value.kind(), "string" | "string_literal") {
        return None;
    }
    static_topic(text(value, source), file.dollar_scope())
}
