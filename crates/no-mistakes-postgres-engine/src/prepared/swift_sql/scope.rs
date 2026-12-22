use super::types::{clean_ident, ImportScope, Scope};
use std::collections::BTreeSet;
use tree_sitter::Node;

pub(super) fn retain_unchanged(outer: &mut Scope, inner: &Scope) {
    outer.retain(|name, proof| inner.get(name) == Some(proof));
}

pub(super) fn collect_file_shadows(node: Node<'_>, source: &str, imports: &mut ImportScope) {
    match node.kind() {
        "import_declaration" => imports.record_import(node, source),
        "class_declaration" => {
            let is_extension = node
                .child(0)
                .and_then(|first| source.get(first.byte_range()))
                .is_some_and(|kw| kw.trim() == "extension");
            if !is_extension {
                if let Some(name) = node.child_by_field_name("name") {
                    imports.record_shadowed_type(source.get(name.byte_range()).unwrap_or_default());
                }
            }
        }
        "protocol_declaration" | "typealias_declaration" => {
            if let Some(name) = node.child_by_field_name("name") {
                imports.record_shadowed_type(source.get(name.byte_range()).unwrap_or_default());
            }
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_file_shadows(child, source, imports);
    }
}

pub(super) fn extract_assignable_ident<'a>(node: Node<'a>, source: &'a str) -> Option<&'a str> {
    match node.kind() {
        "simple_identifier" | "identifier" => source.get(node.byte_range()).map(clean_ident),
        "directly_assignable_expression" => {
            let mut cursor = node.walk();
            let children: Vec<_> = node.named_children(&mut cursor).collect();
            if children.len() == 1 {
                extract_assignable_ident(children[0], source)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub(super) fn pattern_ident<'a>(pattern: Node<'a>, source: &'a str) -> Option<&'a str> {
    let mut cursor = pattern.walk();
    let ident = pattern
        .named_children(&mut cursor)
        .find(|child| child.kind() == "simple_identifier")?;
    source.get(ident.byte_range()).map(clean_ident)
}

pub(super) fn lambda_param_names<'a>(lambda: Node<'a>, source: &'a str) -> Vec<&'a str> {
    let mut names = Vec::new();
    let mut cursor = lambda.walk();
    for child in lambda.named_children(&mut cursor) {
        if child.kind() == "lambda_function_type" {
            collect_lambda_params(child, source, &mut names);
        }
    }
    names
}

fn collect_lambda_params<'a>(node: Node<'a>, source: &'a str, out: &mut Vec<&'a str>) {
    if node.kind() == "lambda_parameter" {
        let mut cursor = node.walk();
        if let Some(ident) = node
            .named_children(&mut cursor)
            .find(|child| matches!(child.kind(), "simple_identifier" | "identifier"))
        {
            if let Some(name) = source.get(ident.byte_range()).map(clean_ident) {
                out.push(name);
            }
        }
        return;
    }
    if node.kind() == "simple_identifier" {
        if let Some(name) = source.get(node.byte_range()).map(clean_ident) {
            out.push(name);
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_lambda_params(child, source, out);
    }
}

pub(super) fn loop_names(node: Node<'_>, source: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut pending: Vec<_> = node.child_by_field_name("item").into_iter().collect();
    while let Some(pattern) = pending.pop() {
        for child in pattern.named_children(&mut pattern.walk()) {
            match child.kind() {
                "pattern" => pending.push(child),
                "simple_identifier" if child.prev_sibling().is_none_or(|n| n.kind() != ".") => {
                    names.insert(clean_ident(&source[child.byte_range()]).to_owned());
                }
                _ => {}
            }
        }
    }
    names
}

pub(super) fn assigned_value(
    node: Node<'_>,
    value: Option<super::types::Binding>,
) -> Option<super::types::Binding> {
    let mut cursor = node.walk();
    if node.children(&mut cursor).any(|child| child.kind() == "=") {
        value
    } else {
        None
    }
}
