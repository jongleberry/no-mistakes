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

pub(super) fn extract_mod_path_attr(node: Node<'_>, source: &str) -> Option<String> {
    let mut prev = node.prev_named_sibling();
    while let Some(sib) = prev {
        match sib.kind() {
            "line_comment" | "block_comment" => prev = sib.prev_named_sibling(),
            "attribute_item" => {
                if let Some(path) = parse_path_attribute(sib, source) {
                    return Some(path);
                }
                prev = sib.prev_named_sibling();
            }
            _ => break,
        }
    }
    None
}

fn parse_path_attribute(attr_item: Node<'_>, source: &str) -> Option<String> {
    let attr = attr_item
        .named_children(&mut attr_item.walk())
        .find(|c| c.kind() == "attribute")?;
    let name = attr.named_child(0)?;
    if source[name.byte_range()].trim() != "path" {
        return None;
    }
    let val = attr
        .child_by_field_name("value")
        .or_else(|| attr.named_child(1))?;
    let raw = source[val.byte_range()].trim();
    raw.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .map(str::to_string)
}

pub(super) fn whole_value_pattern_ident(mut node: Node<'_>, source: &str) -> Option<String> {
    loop {
        match node.kind() {
            "identifier" => {
                let name = clean_ident(&source[node.byte_range()]);
                return (!name.is_empty() && name != "_").then_some(name);
            }
            "mut_pattern" | "ref_pattern" => {
                node = node.named_child(0)?;
            }
            _ => return None,
        }
    }
}

pub(super) fn is_std_expr_macro(name: &str) -> bool {
    matches!(
        name,
        "assert"
            | "assert_eq"
            | "assert_ne"
            | "debug_assert"
            | "debug_assert_eq"
            | "debug_assert_ne"
            | "println"
            | "eprintln"
            | "print"
            | "eprint"
            | "format"
            | "format_args"
            | "write"
            | "writeln"
            | "panic"
            | "todo"
            | "unimplemented"
            | "unreachable"
            | "dbg"
            | "vec"
            | "matches"
    )
}
