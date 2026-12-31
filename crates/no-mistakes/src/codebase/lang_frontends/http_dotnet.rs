use super::super::http_evidence::{static_client_path, NativeHttpCallFact};
use tree_sitter::Node;

pub(crate) fn may_have_dotnet_facts(source: &str) -> bool {
    [
        "GetAsync",
        "GetFromJsonAsync",
        "PostAsync",
        "PostAsJsonAsync",
        "PutAsync",
        "PutAsJsonAsync",
        "PatchAsync",
        "PatchAsJsonAsync",
        "DeleteAsync",
        "HttpRequestMessage",
    ]
    .iter()
    .any(|needle| source.contains(needle))
}

pub(crate) fn extract_dotnet_facts_from_tree(
    tree: &tree_sitter::Tree,
    source: &str,
) -> Vec<NativeHttpCallFact> {
    if !may_have_dotnet_facts(source) {
        return Vec::new();
    }
    let mut calls = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "invocation_expression" => {
                if let Some(fact) = extract_client_invocation(node, source) {
                    calls.push(fact);
                }
            }
            "object_creation_expression" => {
                if let Some(fact) = extract_request_message(node, source) {
                    calls.push(fact);
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    calls.sort();
    calls.dedup();
    calls
}

fn extract_client_invocation(node: Node<'_>, source: &str) -> Option<NativeHttpCallFact> {
    let func = node.child_by_field_name("function")?;
    let name_node = match func.kind() {
        "member_access_expression" => func.child_by_field_name("name")?,
        _ => return None,
    };
    let raw_method = source.get(name_node.byte_range())?;
    let method_name = raw_method.split('<').next().unwrap_or(raw_method).trim();
    let http_method = dotnet_client_method(method_name)?;
    let args = call_args(node);
    let path = string_literal(args.first().copied()?, source)?;
    Some(NativeHttpCallFact {
        method: http_method.to_string(),
        path: dotnet_path(&path)?,
        line: node.start_position().row + 1,
    })
}

fn extract_request_message(node: Node<'_>, source: &str) -> Option<NativeHttpCallFact> {
    let ty = node
        .child_by_field_name("type")
        .and_then(|t| source.get(t.byte_range()))?;
    let short = ty.rsplit(['.', ':']).next().unwrap_or(ty).trim();
    if short != "HttpRequestMessage" {
        return None;
    }
    let args = call_args(node);
    let http_method = request_method(args.first().copied()?, source)?;
    let path = string_literal(args.get(1).copied()?, source)?;
    Some(NativeHttpCallFact {
        method: http_method.to_string(),
        path: dotnet_path(&path)?,
        line: node.start_position().row + 1,
    })
}

fn dotnet_client_method(name: &str) -> Option<&'static str> {
    match name {
        "GetAsync" | "GetFromJsonAsync" => Some("GET"),
        "PostAsync" | "PostAsJsonAsync" => Some("POST"),
        "PutAsync" | "PutAsJsonAsync" => Some("PUT"),
        "PatchAsync" | "PatchAsJsonAsync" => Some("PATCH"),
        "DeleteAsync" => Some("DELETE"),
        _ => None,
    }
}

fn request_method(node: Node<'_>, source: &str) -> Option<&'static str> {
    let text = source.get(node.byte_range())?.trim();
    let last = text.rsplit(['.', ':']).next().unwrap_or(text);
    match last.to_ascii_uppercase().as_str() {
        "GET" => Some("GET"),
        "POST" => Some("POST"),
        "PUT" => Some("PUT"),
        "PATCH" => Some("PATCH"),
        "DELETE" => Some("DELETE"),
        "HEAD" => Some("HEAD"),
        "OPTIONS" => Some("OPTIONS"),
        _ => None,
    }
}

fn call_args(node: Node<'_>) -> Vec<Node<'_>> {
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

fn string_literal(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "string_literal" => source
            .get(node.byte_range())?
            .strip_prefix('"')?
            .strip_suffix('"')
            .map(str::to_string),
        "verbatim_string_literal" => source
            .get(node.byte_range())?
            .strip_prefix("@\"")?
            .strip_suffix('"')
            .map(|s| s.replace("\"\"", "\"")),
        "parenthesized_expression" => string_literal(node.named_child(0)?, source),
        _ => None,
    }
}

fn dotnet_path(raw: &str) -> Option<String> {
    let path = raw.split_once('?').map_or(raw, |(path, _)| path);
    if path.contains('\\') {
        return None;
    }
    static_client_path(raw, false)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "http_dotnet_tests.rs"]
mod tests;
