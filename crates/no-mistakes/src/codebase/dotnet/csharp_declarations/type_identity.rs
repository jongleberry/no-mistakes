use super::super::csharp_namespaces::qualified_name;
use crate::codebase::dotnet::type_model::CSharpTypeDeclaration;
use tree_sitter::Node;

// Normalize block and file-scoped namespaces. A generic type and a
// non-generic type with the same name are distinct containers.
pub(in super::super) fn type_declaration(
    node: Node<'_>,
    source: &str,
) -> Option<CSharpTypeDeclaration> {
    if !is_type_declaration(node.kind()) {
        return None;
    }
    let mut namespaces = Vec::new();
    let mut types = Vec::new();
    let mut current = Some(node);
    while let Some(item) = current {
        current = item.parent();
        match item.kind() {
            kind if is_type_declaration(kind) => {
                let Some(name) = item.child_by_field_name("name") else {
                    continue;
                };
                types.push((
                    source[name.byte_range()]
                        .trim_start_matches('@')
                        .to_string(),
                    type_arity(item),
                ));
            }
            "namespace_declaration" => {
                if let Some(name) = qualified_name(item.child_by_field_name("name"), source) {
                    namespaces.push(name);
                }
            }
            "compilation_unit" => {
                let mut cursor = item.walk();
                let file_scoped = item
                    .named_children(&mut cursor)
                    .find(|n| n.kind() == "file_scoped_namespace_declaration");
                if let Some(name) = qualified_name(
                    file_scoped.and_then(|n| n.child_by_field_name("name")),
                    source,
                ) {
                    namespaces.push(name);
                }
            }
            _ => {}
        }
    }
    namespaces.reverse();
    let namespace = namespaces.join(".");
    types.reverse();
    let (name, arity) = types.pop()?;
    let nesting = types.iter().map(|(name, _)| name.clone()).collect();
    let mut identity_parts = Vec::new();
    if !namespace.is_empty() {
        identity_parts.push(namespace.clone());
    }
    identity_parts.extend(types.iter().map(|(name, arity)| format!("{name}`{arity}")));
    identity_parts.push(format!("{name}`{arity}"));
    Some(CSharpTypeDeclaration {
        name,
        namespace,
        nesting,
        arity,
        identity: identity_parts.join("."),
        start: node.start_byte(),
        end: node.end_byte(),
    })
}

fn is_type_declaration(kind: &str) -> bool {
    matches!(
        kind,
        "class_declaration"
            | "struct_declaration"
            | "interface_declaration"
            | "record_declaration"
            | "enum_declaration"
            | "delegate_declaration"
    )
}

fn type_arity(node: Node<'_>) -> usize {
    let mut cursor = node.walk();
    let list = node
        .named_children(&mut cursor)
        .find(|n| n.kind() == "type_parameter_list");
    list.map_or(0, |list| {
        let mut cursor = list.walk();
        list.named_children(&mut cursor)
            .filter(|param| param.kind() == "type_parameter")
            .count()
    })
}
