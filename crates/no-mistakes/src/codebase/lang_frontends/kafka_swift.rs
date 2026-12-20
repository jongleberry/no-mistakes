use super::kafka_swift_parse::{
    call_arguments, collect_array_topics, find_labeled_arg, is_consumption_strategy_context,
    is_producer_message_callee, nav_suffix_ident, push_consume_topic, swift_topic_literal, text,
};
use std::collections::HashMap;
use tree_sitter::{Node, Parser};

pub(super) fn extract(source: &str) -> (Vec<String>, Vec<String>) {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .expect("compatible Swift grammar");
    let Some(tree) = parser.parse(source, None) else {
        return (Vec::new(), Vec::new());
    };
    let root = tree.root_node();
    if !has_kafka_import(root, source) {
        return (Vec::new(), Vec::new());
    }
    let types = collect_declared_types(root, source);
    let mut produces = Vec::new();
    let mut consumes = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if matches!(node.kind(), "call_expression" | "constructor_expression") {
            collect_call(node, source, &types, &mut produces, &mut consumes);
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

fn has_kafka_import(root: Node<'_>, source: &str) -> bool {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "import_declaration" {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if child.kind() == "identifier" {
                    let first = text(child, source).split('.').next().unwrap_or("").trim();
                    if first == "Kafka" {
                        return true;
                    }
                }
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    false
}

fn collect_declared_types(root: Node<'_>, source: &str) -> HashMap<String, Vec<String>> {
    let mut types: HashMap<String, Vec<String>> = HashMap::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "parameter" => {
                if let (Some(name), Some(ty)) = (
                    node.child_by_field_name("name"),
                    node.child_by_field_name("type"),
                ) {
                    push_type(&mut types, text(name, source), text(ty, source));
                }
            }
            "property_declaration" => {
                let mut cursor = node.walk();
                let mut name = None;
                let mut ty = None;
                for child in node.named_children(&mut cursor) {
                    if child.kind() == "pattern" {
                        name = child.named_child(0);
                    } else if child.kind() == "type_annotation" {
                        ty = Some(child);
                    }
                }
                if let (Some(name), Some(ty)) = (name, ty) {
                    push_type(&mut types, text(name, source), text(ty, source));
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    types
}

fn push_type(types: &mut HashMap<String, Vec<String>>, name: &str, ty: &str) {
    let clean = name.trim().trim_matches('`');
    if !clean.is_empty() && clean != "_" {
        types
            .entry(clean.to_string())
            .or_default()
            .push(ty.trim().to_string());
    }
}

fn collect_call(
    call: Node<'_>,
    source: &str,
    types: &HashMap<String, Vec<String>>,
    produces: &mut Vec<String>,
    consumes: &mut Vec<String>,
) {
    let Some(callee) = call.named_child(0) else {
        return;
    };
    let args = call_arguments(call, source);
    if is_producer_message_callee(callee, source) {
        if let Some(expr) = find_labeled_arg(&args, "topic") {
            if let Some(topic) = swift_topic_literal(expr, source) {
                produces.push(topic);
            }
        }
        return;
    }
    let method = match callee.kind() {
        "navigation_expression" => nav_suffix_ident(callee, source),
        "prefix_expression" => text(callee, source).trim().strip_prefix('.').map(str::trim),
        _ => None,
    };
    let Some(method) = method else {
        return;
    };
    match method {
        "subscribe" if callee.kind() == "navigation_expression" => {
            collect_subscribe(callee, &args, source, types, consumes);
        }
        "group" if is_consumption_strategy_context(call, callee, source) => {
            if let Some(expr) = find_labeled_arg(&args, "topics") {
                collect_array_topics(expr, source, consumes);
            }
        }
        "partition" if is_consumption_strategy_context(call, callee, source) => {
            if let Some(expr) = find_labeled_arg(&args, "topic") {
                push_consume_topic(expr, source, consumes);
            }
        }
        _ => {}
    }
}

fn collect_subscribe(
    callee: Node<'_>,
    args: &[(Option<&str>, Node<'_>)],
    source: &str,
    types: &HashMap<String, Vec<String>>,
    consumes: &mut Vec<String>,
) {
    let Some(target) = callee.child_by_field_name("target") else {
        return;
    };
    let ident = text(target, source).trim();
    let ident = ident
        .strip_prefix("self.")
        .unwrap_or(ident)
        .trim_matches('`');
    if let Some(decls) = types.get(ident) {
        if !decls
            .iter()
            .any(|ty| ty.contains("KafkaConsumer") || ty.contains("Consumer"))
        {
            return;
        }
    }
    if let Some(expr) = find_labeled_arg(args, "topics") {
        collect_array_topics(expr, source, consumes);
    } else if let Some(expr) = find_labeled_arg(args, "topic") {
        push_consume_topic(expr, source, consumes);
    } else if args.len() == 1 && args[0].0.is_none() {
        let expr = args[0].1;
        if expr.kind() == "array_literal" {
            collect_array_topics(expr, source, consumes);
        } else {
            push_consume_topic(expr, source, consumes);
        }
    }
}
