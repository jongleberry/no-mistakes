use super::kafka_csharp_types::{csharp_topic_literal, is_regex_topic, text};
use tree_sitter::Node;

pub(super) fn call_target<'a>(call: Node<'a>, source: &'a str) -> Option<(Node<'a>, &'a str)> {
    let func = call.child_by_field_name("function")?;
    let conditional = no_mistakes_csharp::conditional_access_context(call);
    let (receiver, name_node) = if let Some(context) = conditional {
        match func.kind() {
            "member_access_expression" => (
                func.child_by_field_name("expression")?,
                func.child_by_field_name("name")?,
            ),
            "member_binding_expression" => (
                context.nearest.child_by_field_name("condition")?,
                func.child_by_field_name("name")?,
            ),
            _ => return None,
        }
    } else {
        match func.kind() {
            "member_access_expression" => (
                func.child_by_field_name("expression")?,
                func.child_by_field_name("name")?,
            ),
            "conditional_access_expression" => {
                let binding = func.named_child(1)?;
                (func.named_child(0)?, binding.child_by_field_name("name")?)
            }
            _ => return None,
        }
    };
    let name = text(name_node, source).trim();
    Some((receiver, name.strip_prefix('@').unwrap_or(name)))
}

pub(super) fn collect_args<'a>(
    args_node: Node<'a>,
    source: &'a str,
) -> Vec<(Option<&'a str>, Node<'a>)> {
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

pub(super) fn find_arg<'a>(
    args: &[(Option<&'a str>, Node<'a>)],
    names: &[&str],
    pos: usize,
) -> Option<Node<'a>> {
    if let Some((_, expr)) = args
        .iter()
        .find(|(name, _)| name.is_some_and(|n| names.contains(&n)))
    {
        return Some(*expr);
    }
    args.get(pos)
        .and_then(|(name, expr)| name.is_none().then_some(*expr))
}

pub(super) fn extract_produce_topic(expr: Node<'_>, source: &str) -> Option<String> {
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

pub(super) fn collect_subscribe_topics(expr: Node<'_>, source: &str, out: &mut Vec<String>) {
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
