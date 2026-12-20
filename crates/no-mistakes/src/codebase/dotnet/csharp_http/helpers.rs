use crate::codebase::lang_frontends::{join_route_prefix, normalize_route_path};
use tree_sitter::Node;

pub(super) fn string_literal_value(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "string_literal" => {
            let text = source.get(node.byte_range())?;
            let inner = text.strip_prefix('"')?.strip_suffix('"')?;
            Some(inner.to_string())
        }
        "verbatim_string_literal" => {
            let text = source.get(node.byte_range())?;
            let inner = text.strip_prefix("@\"")?.strip_suffix('"')?;
            Some(inner.replace("\"\"", "\""))
        }
        "raw_string_literal" => {
            let text = source.get(node.byte_range())?;
            let quotes = text.bytes().take_while(|b| *b == b'"').count();
            if quotes < 3 || text.len() < quotes * 2 {
                return None;
            }
            Some(text[quotes..text.len() - quotes].trim().to_string())
        }
        "parenthesized_expression" => {
            let inner = node.named_child(0)?;
            string_literal_value(inner, source)
        }
        _ => None,
    }
}

pub(super) fn is_handler_expr(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => source.get(node.byte_range()).map(str::to_string),
        "member_access_expression" => {
            let text = source.get(node.byte_range())?.trim();
            if text.is_empty()
                || !text
                    .chars()
                    .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '.'))
            {
                return None;
            }
            Some(text.to_string())
        }
        _ => None,
    }
}

pub(super) fn is_router_type(raw_type: &str) -> bool {
    let trimmed = raw_type.trim().trim_end_matches('?');
    let short = trimmed.rsplit(['.', ':']).next().unwrap_or(trimmed);
    matches!(
        short,
        "WebApplication" | "IEndpointRouteBuilder" | "RouteGroupBuilder"
    )
}

pub(super) fn attr_last_name(node: Node<'_>, source: &str) -> Option<String> {
    let name_node = node.child_by_field_name("name")?;
    let raw = source.get(name_node.byte_range())?;
    let last = raw.rsplit(['.', ':']).next().unwrap_or(raw).trim();
    Some(last.strip_prefix('@').unwrap_or(last).to_string())
}

pub(super) fn attr_first_positional_literal(
    node: Node<'_>,
    source: &str,
) -> Option<Option<String>> {
    let mut cursor = node.walk();
    let args = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "attribute_argument_list")?;
    let mut arg_cursor = args.walk();
    let first = args
        .named_children(&mut arg_cursor)
        .find(|child| child.kind() == "attribute_argument")?;
    // Named argument like Name = "foo" or Template = "..."
    if first.child_by_field_name("name").is_some() {
        let name = source
            .get(first.child_by_field_name("name")?.byte_range())?
            .trim();
        if matches!(name, "Template" | "template") {
            let value = first.named_children(&mut first.walk()).last()?;
            return Some(string_literal_value(value, source));
        }
        return Some(None);
    }
    let expr = first.named_child(0)?;
    Some(string_literal_value(expr, source))
}

pub(super) fn join_or_normalize(prefix: Option<&str>, suffix: &str) -> String {
    match prefix {
        Some(p) if !p.is_empty() => join_route_prefix(p, suffix),
        _ => normalize_route_path(suffix),
    }
}

pub(super) fn line_of(node: Node<'_>) -> usize {
    node.start_position().row + 1
}

pub(super) fn invocation_args(node: Node<'_>) -> Vec<Node<'_>> {
    let Some(args) = node.child_by_field_name("arguments") else {
        return Vec::new();
    };
    let mut cursor = args.walk();
    args.named_children(&mut cursor)
        .filter_map(|arg| {
            if arg.kind() == "argument" {
                arg.named_child(0)
            } else {
                Some(arg)
            }
        })
        .collect()
}
