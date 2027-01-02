use super::type_identity::type_declaration;
use super::DeclSink;
use crate::codebase::dotnet::csharp_type_shape::type_shape;
use crate::codebase::dotnet::type_model::CSharpMemberType;
use tree_sitter::Node;

pub(super) fn record(node: Node<'_>, source: &str, sink: &mut DeclSink) {
    let Some(owner_node) = enclosing_type_node(node) else {
        return;
    };
    let Some(owner) = type_identity(owner_node, source, sink) else {
        return;
    };
    let type_node = if node.kind() == "property_declaration" {
        node.child_by_field_name("type")
    } else {
        let mut cursor = node.walk();
        let declaration = node
            .named_children(&mut cursor)
            .find(|child| child.kind() == "variable_declaration");
        declaration.and_then(|declaration| declaration.child_by_field_name("type"))
    };
    let Some(type_name) = type_node
        .and_then(|ty| type_shape(ty, source))
        .map(|shape| shape.canonical_name())
    else {
        return;
    };
    if node.kind() == "property_declaration" {
        if let Some(name) = node.child_by_field_name("name") {
            push_member_type(&owner, name, &type_name, source, sink);
        }
        return;
    }
    let mut cursor = node.walk();
    for declaration in node
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "variable_declaration")
    {
        let mut declaration_cursor = declaration.walk();
        for declarator in declaration
            .named_children(&mut declaration_cursor)
            .filter(|child| child.kind() == "variable_declarator")
        {
            if let Some(name) = declarator.child_by_field_name("name") {
                push_member_type(&owner, name, &type_name, source, sink);
            }
        }
    }
}

fn type_identity(node: Node<'_>, source: &str, sink: &mut DeclSink) -> Option<String> {
    if let Some(identity) = sink.type_identities.get(&node.id()) {
        return Some(identity.clone());
    }
    let identity = type_declaration(node, source)?.identity;
    sink.type_identities.insert(node.id(), identity.clone());
    Some(identity)
}

fn enclosing_type_node(mut node: Node<'_>) -> Option<Node<'_>> {
    while let Some(parent) = node.parent() {
        if matches!(
            parent.kind(),
            "class_declaration"
                | "struct_declaration"
                | "interface_declaration"
                | "record_declaration"
        ) {
            return Some(parent);
        }
        node = parent;
    }
    None
}

fn push_member_type(
    owner: &str,
    name: Node<'_>,
    type_name: &str,
    source: &str,
    sink: &mut DeclSink,
) {
    let raw = &source[name.byte_range()];
    let name = raw.strip_prefix('@').unwrap_or(raw);
    if !name.is_empty() {
        sink.member_types.push(CSharpMemberType {
            owner: owner.into(),
            name: name.into(),
            type_name: type_name.into(),
        });
    }
}
