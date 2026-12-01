use super::kafka_named_produce::{blank, Scan};
use tree_sitter::{Node, Parser};

pub(super) fn scan(source: &str) -> Scan {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("compatible Rust grammar");
    let tree = parser
        .parse(source, None)
        .expect("source parse is not cancelled");
    let mut produces = Vec::new();
    let mut consumes = Vec::new();
    let mut scan_source = source.as_bytes().to_vec();
    let mut code = source.as_bytes().to_vec();
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        match node.kind() {
            "call_expression" => {
                produces.extend(call_topic(node, source));
                super::kafka_subscription::collect_rust(node, source, &mut consumes);
            }
            "token_tree" | "token_repetition" => macro_topics(node, source, &mut produces),
            "line_comment" | "block_comment" | "shebang" => {
                blank(&mut scan_source[node.byte_range()]);
                blank(&mut code[node.byte_range()]);
                continue;
            }
            "string_literal" | "raw_string_literal" | "char_literal" => {
                blank(&mut code[node.byte_range()]);
                continue;
            }
            _ => {}
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    Scan {
        source: String::from_utf8(scan_source).expect("comment mask preserves UTF-8"),
        code: String::from_utf8(code).expect("literal mask preserves UTF-8"),
        produces,
        consumes,
    }
}

fn call_topic(call: Node<'_>, source: &str) -> Option<String> {
    let mut function = call.child_by_field_name("function")?;
    if function.kind() == "generic_function" {
        function = function.child_by_field_name("function")?;
    }
    if function.kind() != "scoped_identifier"
        || identifier(function.child_by_field_name("name")?, source) != "to"
        || !record_name(function.child_by_field_name("path")?, source)
    {
        return None;
    }
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let first = arguments
        .named_children(&mut cursor)
        .find(|node| !node.is_extra())?;
    literal_topic(first, source)
}

fn record_name(mut node: Node<'_>, source: &str) -> bool {
    if matches!(node.kind(), "generic_type" | "generic_type_with_turbofish") {
        let Some(ty) = node.child_by_field_name("type") else {
            return false;
        };
        node = ty;
    }
    let name = node.child_by_field_name("name").unwrap_or(node);
    matches!(identifier(name, source), "FutureRecord" | "BaseRecord")
}

fn macro_topics(tree: Node<'_>, source: &str, topics: &mut Vec<String>) {
    let mut cursor = tree.walk();
    let tokens: Vec<_> = tree
        .children(&mut cursor)
        .filter(|node| !node.is_extra())
        .collect();
    for [record, separator, method, args] in tokens.array_windows::<4>() {
        if !record_name(*record, source)
            || separator.kind() != "::"
            || identifier(*method, source) != "to"
            || args.kind() != "token_tree"
        {
            continue;
        }
        let mut cursor = args.walk();
        let mut children = args.children(&mut cursor).filter(|node| !node.is_extra());
        if let (Some(open), Some(value), Some(end)) =
            (children.next(), children.next(), children.next())
        {
            if open.kind() == "(" && matches!(end.kind(), ")" | ",") {
                topics.extend(literal_topic(value, source));
            }
        }
    }
}

pub(super) fn literal_topic(value: Node<'_>, source: &str) -> Option<String> {
    if value.has_error() || !matches!(value.kind(), "string_literal" | "raw_string_literal") {
        return None;
    }
    let token = text(value, source);
    if token.contains(['\n', '\r']) {
        return None;
    }
    let body = syn::parse_str::<syn::LitStr>(token).ok()?.value();
    (!body.is_empty() && !body.contains(['\n', '\r'])).then_some(body)
}

fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    &source[node.byte_range()]
}

fn identifier<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    let name = text(node, source);
    name.strip_prefix("r#").unwrap_or(name)
}
