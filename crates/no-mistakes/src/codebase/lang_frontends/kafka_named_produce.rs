use super::kafka::KafkaFile;
use super::{kafka_ruby_keywords, kafka_string_literals};
use tree_sitter::{Node, Parser};

type CallArguments = for<'tree> fn(Node<'tree>, &str) -> Option<Node<'tree>>;

pub(super) struct Scan {
    pub(super) source: String,
    pub(super) code: String,
    pub(super) produces: Vec<String>,
}

pub(super) fn scan_source(source: &str, file: KafkaFile) -> Option<Scan> {
    let (language, arguments): (_, Option<CallArguments>) = match file {
        KafkaFile::Ruby => (tree_sitter_ruby::LANGUAGE, Some(ruby_arguments)),
        KafkaFile::Dart => (tree_sitter_dart::LANGUAGE, Some(dart_arguments)),
        KafkaFile::Java => (tree_sitter_java::LANGUAGE, None),
        KafkaFile::Php => (tree_sitter_php::LANGUAGE_PHP_ONLY, None),
        _ => return None,
    };
    let mut parser = Parser::new();
    parser
        .set_language(&language.into())
        .expect("compatible grammar");
    let mut tree = parser.parse(source, None)?;
    if matches!(file, KafkaFile::Php) && tree.root_node().has_error() {
        parser
            .set_language(&tree_sitter_php::LANGUAGE_PHP.into())
            .expect("compatible mixed PHP grammar");
        if let Some(mixed) = parser.parse(source, None) {
            let root = mixed.root_node();
            let mut cursor = root.walk();
            let has_tag = root
                .named_children(&mut cursor)
                .any(|node| node.kind() == "php_tag" && !php_literal_tag(tree.root_node(), node));
            drop(cursor);
            if has_tag {
                tree = mixed;
            }
        }
    }
    let mut produces = Vec::new();
    let mut scan_source = source.as_bytes().to_vec();
    let mut code = source.as_bytes().to_vec();
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        if let Some(args) = arguments.and_then(|lookup| lookup(node, source)) {
            collect_arguments(&mut produces, args, source, file);
        }
        match node.kind() {
            "comment"
            | "line_comment"
            | "block_comment"
            | "documentation_comment"
            | "documentation_block_comment" => {
                blank(&mut scan_source[node.byte_range()]);
                blank(&mut code[node.byte_range()]);
            }
            "heredoc_body" if !matches!(file, KafkaFile::Php) => {
                blank(&mut code[node.byte_range()]);
            }
            "string" | "string_literal" | "string_array" | "subshell" | "regex"
            | "delimited_symbol" | "symbol_array" => {
                blank(&mut code[node.byte_range()]);
            }
            "string_content" | "escape_sequence" | "nowdoc" | "text"
                if matches!(file, KafkaFile::Php) =>
            {
                blank(&mut code[node.byte_range()]);
            }
            "interpolation" | "template_substitution" => {
                code[node.byte_range()].copy_from_slice(&scan_source[node.byte_range()]);
            }
            _ => {}
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    Some(Scan {
        source: String::from_utf8(scan_source).expect("comment mask preserves UTF-8"),
        code: String::from_utf8(code).expect("source mask preserves UTF-8"),
        produces,
    })
}

fn php_literal_tag(root: Node<'_>, tag: Node<'_>) -> bool {
    let mut ancestor = root.descendant_for_byte_range(tag.start_byte(), tag.end_byte());
    while let Some(node) = ancestor {
        if matches!(
            node.kind(),
            "string" | "encapsed_string" | "heredoc" | "nowdoc" | "comment"
        ) {
            return true;
        }
        ancestor = node.parent();
    }
    false
}

pub(super) fn blank(bytes: &mut [u8]) {
    for byte in bytes {
        if !matches!(*byte, b'\n' | b'\r') {
            *byte = b' ';
        }
    }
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
        "cascade_call_expression" => node.child_by_field_name("function").unwrap_or(node),
        _ => return None,
    };
    (text(callee.child_by_field_name("property")?, source) == "produce")
        .then(|| node.child_by_field_name("arguments"))
        .flatten()
}

fn collect_arguments(values: &mut Vec<String>, args: Node<'_>, source: &str, file: KafkaFile) {
    let mut cursor = args.walk();
    let arguments: Vec<_> = args
        .named_children(&mut cursor)
        .filter(|node| !node.is_extra() && node.kind() != "block_argument")
        .collect();
    if matches!(file, KafkaFile::Ruby) {
        values.extend(kafka_ruby_keywords::topic(&arguments, source));
        return;
    }
    let last_positional = arguments
        .iter()
        .rposition(|argument| argument.kind() != "named_argument");
    for (index, arg) in arguments.into_iter().enumerate() {
        if arg.kind() == "set_or_map_literal" && Some(index) == last_positional {
            values.extend(dart_map_topic(arg, source));
        } else if let Some(topic) = topic(arg, source, file) {
            values.push(topic);
        }
    }
}

fn dart_map_topic(map: Node<'_>, source: &str) -> Option<String> {
    let mut cursor = map.walk();
    let mut topic = None;
    for entry in map
        .named_children(&mut cursor)
        .filter(|node| !node.is_extra())
    {
        match dart_map_key(entry, source) {
            Some(true) => {
                topic = entry
                    .child_by_field_name("value")
                    .filter(|value| value.kind() == "string_literal")
                    .and_then(|value| kafka_string_literals::topic(value, source, KafkaFile::Dart));
            }
            Some(false) => {}
            None => topic = None,
        }
    }
    topic
}

fn dart_map_key(entry: Node<'_>, source: &str) -> Option<bool> {
    let key = entry.child_by_field_name("key")?;
    match key.kind() {
        "string_literal" => kafka_string_literals::static_string(key, source, KafkaFile::Dart)
            .map(|value| value == "topic"),
        "decimal_integer_literal" | "hex_integer_literal" | "true" | "false" => Some(false),
        _ => None,
    }
}

fn topic(node: Node<'_>, source: &str, file: KafkaFile) -> Option<String> {
    if node.kind() != "named_argument" {
        return None;
    }
    let mut cursor = node.walk();
    let mut parts = node
        .named_children(&mut cursor)
        .filter(|part| !part.is_extra());
    let key = parts.next()?.named_child(0)?;
    let value = parts.next()?;
    if text(key, source) != "topic" || value.kind() != "string_literal" {
        return None;
    }
    kafka_string_literals::topic(value, source, file)
}
