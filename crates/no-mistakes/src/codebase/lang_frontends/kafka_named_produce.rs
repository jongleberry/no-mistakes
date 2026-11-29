use super::kafka::KafkaFile;
use super::kafka_topic_text::static_topic;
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
                .any(|node| node.kind() == "php_tag");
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
    let last_positional = arguments.iter().rposition(|argument| {
        !matches!(file, KafkaFile::Dart) || argument.kind() != "named_argument"
    });
    for (index, arg) in arguments.into_iter().enumerate() {
        let hash = match arg.kind() {
            "hash" | "set_or_map_literal" if Some(index) == last_positional => Some(arg),
            "hash_splat_argument" if matches!(file, KafkaFile::Ruby) => {
                let mut cursor = arg.walk();
                let literal = arg
                    .named_children(&mut cursor)
                    .find(|node| !node.is_extra());
                literal.filter(|node| node.kind() == "hash")
            }
            _ => None,
        };
        if let Some(hash) = hash {
            let mut cursor = hash.walk();
            values.extend(
                hash.named_children(&mut cursor)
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
    let bare_topic =
        key_text == "topic" && (key.kind() == "hash_key_symbol" || node.kind() == "named_argument");
    let ruby_symbol_key = key.kind() == "simple_symbol" && key_text == ":topic";
    let topic_key = bare_topic
        || ruby_symbol_key
        || (dart_string_key && literal_topic(key_text, file).as_deref() == Some("topic"));
    if !topic_key || value.has_error() || !matches!(value.kind(), "string" | "string_literal") {
        return None;
    }
    literal_topic(text(value, source), file)
}

fn literal_topic(literal: &str, file: KafkaFile) -> Option<String> {
    if matches!(file, KafkaFile::Dart) {
        if let Some(raw) = literal.strip_prefix('r') {
            let delimiter = ["\"\"\"", "'''", "\"", "'"]
                .into_iter()
                .find(|delimiter| raw.starts_with(delimiter))?;
            let body = raw.strip_prefix(delimiter)?.strip_suffix(delimiter)?;
            return (!body.is_empty() && !body.contains(delimiter) && !body.contains(['\n', '\r']))
                .then(|| body.to_string());
        }
    }
    static_topic(literal, file.dollar_scope())
}
