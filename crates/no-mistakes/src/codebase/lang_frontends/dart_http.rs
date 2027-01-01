use super::super::http_evidence::{unquote_any_string, NativeHttpCallFact};
use tree_sitter::{Node, Parser};

pub(crate) fn extract_http_call_facts(source: &str) -> Vec<NativeHttpCallFact> {
    parse(source).1
}

pub(super) fn dart_parser() -> Parser {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_dart::LANGUAGE.into())
        .expect("compatible Dart grammar");
    parser
}

pub(super) fn parse(source: &str) -> (Option<tree_sitter::Tree>, Vec<NativeHttpCallFact>) {
    let mut parser = dart_parser();
    let Some(tree) = parser.parse(source, None) else {
        return (None, Vec::new());
    };
    let mut calls = Vec::new();
    if tree.root_node().has_error() {
        let wrapped = format!("void _() {{\n{source}\n}}");
        if let Some(wrapped_tree) = parser
            .parse(&wrapped, None)
            .filter(|t| !t.root_node().has_error())
        {
            visit(wrapped_tree.root_node(), &wrapped, &mut calls);
            for call in &mut calls {
                call.line = call.line.saturating_sub(1).max(1);
            }
            calls.sort();
            calls.dedup();
            return (Some(tree), calls);
        }
    }
    visit(tree.root_node(), source, &mut calls);
    calls.sort();
    calls.dedup();
    (Some(tree), calls)
}

fn visit(node: Node<'_>, source: &str, out: &mut Vec<NativeHttpCallFact>) {
    if node.kind() == "call_expression" {
        if let Some((recv, member, args)) = member_call(node, source) {
            let line = node.start_position().row + 1;
            if recv == "Uri" && member == "parse" {
                let parent = std::iter::successors(node.parent(), |n| n.parent())
                    .find(|n| n.kind() == "call_expression");
                if parent.and_then(|p| member_call(p, source)).is_some_and(
                    |(receiver, verb, arguments)| {
                        receiver == "http"
                            && dart_http_verb(verb).is_some()
                            && first_arg(arguments) == Some(node)
                    },
                ) {
                    return;
                }
                if let Some(raw) = first_string_arg(args, source) {
                    if let Some(path) = static_path(&raw) {
                        out.push(NativeHttpCallFact {
                            method: "*".to_string(),
                            path,
                            line,
                        });
                    }
                }
            } else if recv == "http" {
                if let Some(verb) = dart_http_verb(member) {
                    if let Some(path) = first_url_or_uri_path(args, source) {
                        out.push(NativeHttpCallFact {
                            method: verb.to_string(),
                            path,
                            line,
                        });
                    }
                }
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        visit(child, source, out);
    }
}

fn member_call<'a>(call: Node<'a>, source: &'a str) -> Option<(&'a str, &'a str, Node<'a>)> {
    if call.kind() != "call_expression" {
        return None;
    }
    let callee = call.child_by_field_name("function")?;
    let prop = callee.child_by_field_name("property")?;
    let obj = callee
        .child_by_field_name("object")
        .or_else(|| callee.named_child(0))?;
    let args = call.child_by_field_name("arguments")?;
    Some((
        source.get(obj.byte_range())?.trim(),
        source.get(prop.byte_range())?.trim(),
        args,
    ))
}

fn first_arg(args: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = args.walk();
    let arg = args
        .named_children(&mut cursor)
        .find(|n| !n.is_extra() && n.kind() != "named_argument")?;
    let inner = if arg.kind() == "argument" {
        arg.named_child(0).unwrap_or(arg)
    } else {
        arg
    };
    Some(inner)
}

fn first_url_or_uri_path(args: Node<'_>, source: &str) -> Option<String> {
    if let Some(raw) = first_string_arg(args, source) {
        return static_path(&raw);
    }
    let arg = first_arg(args)?;
    let (recv, member, uri_args) = member_call(arg, source)?;
    if recv != "Uri" || member != "parse" {
        return None;
    }
    static_path(&first_string_arg(uri_args, source)?)
}

fn first_string_arg(args: Node<'_>, source: &str) -> Option<String> {
    let first = first_arg(args)?;
    if !matches!(first.kind(), "string_literal" | "raw_string_literal") {
        return None;
    }
    let raw = source.get(first.byte_range())?;
    if !raw.starts_with("r'") && !raw.starts_with("r\"") && raw.contains('$') {
        return None;
    }
    unquote_any_string(raw).map(str::to_string)
}

fn static_path(raw: &str) -> Option<String> {
    (!raw.contains('$')).then_some(raw).and_then(normalize_path)
}

fn normalize_path(raw: &str) -> Option<String> {
    let path = hosted_path(raw).unwrap_or(raw);
    let path = path.split(['?', '#']).next().unwrap_or(path);
    path.starts_with('/').then(|| path.to_string())
}

fn hosted_path(raw: &str) -> Option<&str> {
    let rest = raw.split_once("://")?.1;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    rest[end..].starts_with('/').then_some(&rest[end..])
}

fn dart_http_verb(name: &str) -> Option<&'static str> {
    match name {
        "get" => Some("GET"),
        "post" => Some("POST"),
        "put" => Some("PUT"),
        "patch" => Some("PATCH"),
        "delete" => Some("DELETE"),
        _ => None,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "dart_http_tests.rs"]
mod tests;
