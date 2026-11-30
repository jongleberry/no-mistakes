use super::kafka::KafkaFile;
use super::kafka_string_literals;
use tree_sitter::Node;

pub(super) fn topic(arguments: &[Node<'_>], source: &str) -> Option<String> {
    let mut pending: Vec<_> = arguments
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(index, &arg)| {
            (arg.kind() != "hash" || index + 1 == arguments.len()).then_some(arg)
        })
        .collect();
    let mut topic = None;
    while let Some(arg) = pending.pop() {
        match arg.kind() {
            "hash" => {
                let start = pending.len();
                let mut cursor = arg.walk();
                pending.extend(
                    arg.named_children(&mut cursor)
                        .filter(|part| !part.is_extra()),
                );
                pending[start..].reverse();
            }
            "hash_splat_argument" => {
                let mut cursor = arg.walk();
                let hash = arg
                    .named_children(&mut cursor)
                    .find(|part| !part.is_extra());
                if let Some(hash) = hash.filter(|node| !node.has_error() && node.kind() == "hash") {
                    pending.push(hash);
                } else if !hash.is_some_and(|node| node.kind() == "nil") {
                    topic = None;
                }
            }
            "pair" => match key_is_topic(arg, source) {
                Some(true) => {
                    topic = arg
                        .child_by_field_name("value")
                        .filter(|value| value.kind() == "string")
                        .and_then(|value| {
                            kafka_string_literals::topic(value, source, KafkaFile::Ruby)
                        });
                }
                Some(false) => {}
                None => topic = None,
            },
            _ => {}
        }
    }
    topic
}

fn key_is_topic(pair: Node<'_>, source: &str) -> Option<bool> {
    let key = pair.child_by_field_name("key")?;
    let raw = &source[key.byte_range()];
    match key.kind() {
        "hash_key_symbol" => Some(raw == "topic"),
        "simple_symbol" => Some(raw == ":topic"),
        "string" => {
            let mut cursor = pair.walk();
            if pair.children(&mut cursor).any(|part| part.kind() == ":") {
                kafka_string_literals::static_string(key, source, KafkaFile::Ruby)
                    .map(|value| value == "topic")
            } else {
                Some(false)
            }
        }
        "integer" | "float" | "true" | "false" | "nil" => Some(false),
        _ => None,
    }
}
