use super::kafka_csharp_calls::{
    call_target, collect_args, collect_subscribe_topics, extract_produce_topic, find_arg,
};
use super::kafka_csharp_scopes::ScopeStack;
use super::kafka_csharp_types::has_confluent_kafka_reference;
use tree_sitter::{Node, Parser};

const TYPE_SCOPES: &[&str] = &[
    "class_declaration",
    "struct_declaration",
    "record_declaration",
    "interface_declaration",
];
const CALLABLE_SCOPES: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "local_function_statement",
    "operator_declaration",
    "conversion_operator_declaration",
    "accessor_declaration",
    "lambda_expression",
    "anonymous_method_expression",
];
const LOCAL_SCOPES: &[&str] = &[
    "block",
    "for_statement",
    "using_statement",
    "fixed_statement",
    "catch_clause",
    "switch_section",
    "switch_expression_arm",
];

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
    let mut scopes = ScopeStack::new();
    let mut produces = Vec::new();
    let mut consumes = Vec::new();
    walk_node(root, source, &mut scopes, &mut produces, &mut consumes);
    produces.sort();
    produces.dedup();
    consumes.sort();
    consumes.dedup();
    (produces, consumes)
}

fn walk_node<'a>(
    node: Node<'a>,
    source: &'a str,
    scopes: &mut ScopeStack<'a>,
    produces: &mut Vec<String>,
    consumes: &mut Vec<String>,
) {
    let kind = node.kind();
    match kind {
        "foreach_statement" => return walk_foreach(node, source, scopes, produces, consumes),
        "variable_declaration" => {
            let is_field = node.parent().is_some_and(|p| {
                matches!(p.kind(), "field_declaration" | "event_field_declaration")
            });
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk_node(child, source, scopes, produces, consumes);
                if !is_field && child.kind() == "variable_declarator" {
                    scopes.bind_declarator(node, child, source);
                }
            }
            return;
        }
        "declaration_expression" | "declaration_pattern" | "catch_declaration" => {
            scopes.bind_typed_node(node, source);
        }
        "invocation_expression" => collect_invocation(node, source, scopes, produces, consumes),
        _ => {}
    }
    let pushed = if TYPE_SCOPES.contains(&kind) {
        scopes.push_type(node, source);
        true
    } else if CALLABLE_SCOPES.contains(&kind) {
        scopes.push_callable(node, source);
        true
    } else if LOCAL_SCOPES.contains(&kind) {
        scopes.push_local();
        true
    } else {
        false
    };
    walk_children(node, source, scopes, produces, consumes);
    if pushed {
        scopes.pop();
    }
}

fn walk_foreach<'a>(
    node: Node<'a>,
    source: &'a str,
    scopes: &mut ScopeStack<'a>,
    produces: &mut Vec<String>,
    consumes: &mut Vec<String>,
) {
    if let Some(right) = node.child_by_field_name("right") {
        walk_node(right, source, scopes, produces, consumes);
    }
    scopes.push_local();
    scopes.bind_foreach(node, source);
    if let Some(body) = node.child_by_field_name("body") {
        walk_node(body, source, scopes, produces, consumes);
    }
    scopes.pop();
}

fn walk_children<'a>(
    node: Node<'a>,
    source: &'a str,
    scopes: &mut ScopeStack<'a>,
    produces: &mut Vec<String>,
    consumes: &mut Vec<String>,
) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk_node(child, source, scopes, produces, consumes);
    }
}

fn collect_invocation(
    call: Node<'_>,
    source: &str,
    scopes: &ScopeStack<'_>,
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
            if args.len() >= 2 && scopes.receiver_allowed(receiver, source, "Producer") =>
        {
            if let Some(expr) = find_arg(&args, &["topic", "topicPartition"], 0) {
                if let Some(topic) = extract_produce_topic(expr, source) {
                    produces.push(topic);
                }
            }
        }
        "Subscribe" if args.len() == 1 && scopes.receiver_allowed(receiver, source, "Consumer") => {
            if let Some(expr) = find_arg(&args, &["topic", "topics"], 0) {
                collect_subscribe_topics(expr, source, consumes);
            }
        }
        _ => {}
    }
}
