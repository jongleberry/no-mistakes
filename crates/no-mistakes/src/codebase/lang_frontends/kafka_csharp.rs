use super::kafka_csharp_types::{
    collect_declared_types, csharp_topic_literal, find_arg, has_confluent_kafka_reference,
    is_regex_topic, receiver_allowed, text,
};
use std::collections::HashMap;
use tree_sitter::{Node, Parser};

pub(super) fn extract(source: &str) -> (Vec<String>, Vec<String>) {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("compatible C# grammar");
    let Some(tree) = parser.parse(source, None) else {
        return (Vec::new(), Vec::new());
    };
    let root = tree.root_node();
    if !has_confluent_kafka_reference(root, source) {
        return (Vec::new(), Vec::new());
    }
    let types = collect_declared_types(root, source);
    let mut produces = Vec::new();
    let mut consumes = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "invocation_expression" {
            collect_invocation(node, source, &types, &mut produces, &mut consumes);
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    produces.sort();
    produces.dedup();
    consumes.sort();
    consumes.dedup();
    (produces, consumes)
}

fn collect_invocation(
    call: Node<'_>,
    source: &str,
    types: &HashMap<String, Vec<String>>,
    produces: &mut Vec<String>,
    consumes: &mut Vec<String>,
) {
    let Some((receiver, method)) = call_target(call, source) else {
        return;
    };
    let Some(args_node) = call.child_by_field_name("arguments") else {
        return;
    };
    let args = collect_args(args_node, source);
    match method {
        "ProduceAsync" | "Produce"
            if args.len() >= 2 && receiver_allowed(receiver, source, types, "Producer") =>
        {
            if let Some(expr) = find_arg(&args, &["topic", "topicPartition"], 0) {
                if let Some(topic) = extract_produce_topic(expr, source) {
                    produces.push(topic);
                }
            }
        }
        "Subscribe" if args.len() == 1 && receiver_allowed(receiver, source, types, "Consumer") => {
            if let Some(expr) = find_arg(&args, &["topic", "topics"], 0) {
                collect_subscribe_topics(expr, source, consumes);
            }
        }
        _ => {}
    }
}

fn call_target<'a>(call: Node<'a>, source: &'a str) -> Option<(Node<'a>, &'a str)> {
    let func = call.child_by_field_name("function")?;
    let (receiver, name_node) = match func.kind() {
        "member_access_expression" => (
            func.child_by_field_name("expression")?,
            func.child_by_field_name("name")?,
        ),
        "conditional_access_expression" => {
            let binding = func.named_child(1)?;
            (func.named_child(0)?, binding.child_by_field_name("name")?)
        }
        _ => return None,
    };
    let name = text(name_node, source).trim();
    Some((receiver, name.strip_prefix('@').unwrap_or(name)))
}

fn collect_args<'a>(args_node: Node<'a>, source: &'a str) -> Vec<(Option<&'a str>, Node<'a>)> {
    let mut cursor = args_node.walk();
    args_node
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "argument")
        .filter_map(|arg| {
            let name_node = arg.child_by_field_name("name").or_else(|| {
                let mut c = arg.walk();
                let found = arg
                    .named_children(&mut c)
                    .find(|n| n.kind() == "name_colon");
                found
            });
            let name = name_node
                .map(|n| text(n, source).trim().trim_end_matches(':').trim())
                .map(|n| n.strip_prefix('@').unwrap_or(n));
            let mut inner = arg.walk();
            let value = arg
                .named_children(&mut inner)
                .filter(|n| !n.is_extra() && Some(*n) != name_node)
                .last()?;
            Some((name, value))
        })
        .collect()
}

fn extract_produce_topic(expr: Node<'_>, source: &str) -> Option<String> {
    if let Some(topic) = csharp_topic_literal(expr, source) {
        return Some(topic);
    }
    if expr.kind() == "object_creation_expression" {
        let ty = text(expr.child_by_field_name("type")?, source)
            .split_whitespace()
            .collect::<String>();
        let short = ty.rsplit(['.', ':']).next().unwrap_or("");
        if short == "TopicPartition" {
            let args = collect_args(expr.child_by_field_name("arguments")?, source);
            let topic_expr = find_arg(&args, &["topic"], 0)?;
            return csharp_topic_literal(topic_expr, source);
        }
    }
    None
}

fn collect_subscribe_topics(expr: Node<'_>, source: &str, out: &mut Vec<String>) {
    if let Some(topic) = csharp_topic_literal(expr, source) {
        if !is_regex_topic(&topic) {
            out.push(topic);
        }
        return;
    }
    let container = match expr.kind() {
        "collection_expression" => Some(expr),
        "implicit_array_creation_expression"
        | "array_creation_expression"
        | "object_creation_expression" => {
            let mut cursor = expr.walk();
            let found = expr
                .named_children(&mut cursor)
                .find(|c| c.kind() == "initializer_expression");
            found
        }
        _ => None,
    };
    let Some(container) = container else {
        return;
    };
    let mut cursor = container.walk();
    for mut target in container.named_children(&mut cursor) {
        while matches!(target.kind(), "collection_element" | "expression_element") {
            let Some(inner) = target.named_child(0) else {
                break;
            };
            target = inner;
        }
        if let Some(topic) = csharp_topic_literal(target, source) {
            if !is_regex_topic(&topic) {
                out.push(topic);
            }
        }
    }
}
