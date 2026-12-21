use super::parse_bindings::extract_type_path;
use super::parse_use::clean_ident;
use tree_sitter::Node;

pub(super) fn rust_node_scope(node: Node<'_>, source: &str) -> (Option<String>, bool) {
    let (mut parts, mut inside_body, mut current) = (Vec::new(), false, node.parent());
    while let Some(parent) = current {
        match parent.kind() {
            "block" | "declaration_list" | "field_declaration_list" | "enum_variant_list" => {
                inside_body = true;
            }
            "function_item" | "mod_item" | "struct_item" | "enum_item" | "trait_item" => {
                if let Some(n) = parent.child_by_field_name("name") {
                    parts.push(clean_ident(&source[n.byte_range()]));
                }
            }
            "impl_item" => {
                if let Some(ty) = parent
                    .child_by_field_name("type")
                    .and_then(|t| extract_type_path(t, source))
                {
                    parts.push(ty.join("::"));
                }
            }
            "use_declaration" | "extern_crate_declaration" => return (None, true),
            _ => {}
        }
        current = parent.parent();
    }
    if parts.is_empty() {
        return (None, true);
    }
    parts.reverse();
    (Some(parts.join("::")), !inside_body)
}
