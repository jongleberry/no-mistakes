use super::types::{clean_ident, Scope, UsingScope};
use std::collections::BTreeSet;
use tree_sitter::Node;

pub(super) fn retain_unchanged(outer: &mut Scope, inner: &Scope) {
    outer.retain(|name, proof| inner.get(name) == Some(proof));
}

pub(super) fn remove_lambda_params(node: Node<'_>, source: &str, scope: &mut Scope) {
    if node.kind() == "identifier" {
        let name = clean_ident(source.get(node.byte_range()).unwrap_or_default());
        scope.remove(name);
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "parameter" {
            if let Some(name) = child.child_by_field_name("name") {
                scope.remove(clean_ident(
                    source.get(name.byte_range()).unwrap_or_default(),
                ));
            }
        } else {
            remove_lambda_params(child, source, scope);
        }
    }
}

pub(super) fn collect_file_shadows(node: Node<'_>, source: &str, usings: &mut UsingScope) {
    if matches!(
        node.kind(),
        "class_declaration"
            | "struct_declaration"
            | "record_declaration"
            | "interface_declaration"
            | "enum_declaration"
    ) {
        if let Some(name) = node.child_by_field_name("name") {
            usings.record_shadowed_type(source.get(name.byte_range()).unwrap_or_default());
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_file_shadows(child, source, usings);
    }
}

pub(super) fn collect_mutations(node: Node<'_>, source: &str, out: &mut BTreeSet<String>) {
    if node.kind() == "assignment_expression" {
        if let Some(left) = node.child_by_field_name("left") {
            if left.kind() == "identifier" {
                out.insert(
                    clean_ident(source.get(left.byte_range()).unwrap_or_default()).to_owned(),
                );
            } else if left.kind() == "member_access_expression" {
                if let Some(recv) = left.child_by_field_name("expression") {
                    if recv.kind() == "identifier" {
                        out.insert(
                            clean_ident(source.get(recv.byte_range()).unwrap_or_default())
                                .to_owned(),
                        );
                    }
                }
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_mutations(child, source, out);
    }
}
