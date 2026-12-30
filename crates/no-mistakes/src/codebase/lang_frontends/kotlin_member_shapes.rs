use super::super::super::facts::KotlinMemberShape;
use super::{has_token, named_children, text, KotlinSymbols};
use tree_sitter::Node;

// Only index public members with signatures we can establish at a call.
// In particular, never equate two unknown types just because arity agrees.
pub(super) fn declaration(
    node: Node<'_>,
    source: &str,
    symbols: &KotlinSymbols,
) -> Option<KotlinMemberShape> {
    let parts = named_children(node);
    for part in &parts {
        if part.kind() == "modifiers"
            && named_children(*part).iter().any(|modifier| {
                modifier.kind() == "visibility_modifier" && text(*modifier, source) != "public"
            })
        {
            return None;
        }
    }
    if node.kind() == "property_declaration" {
        return Some(KotlinMemberShape::Property);
    }
    let params = parts
        .into_iter()
        .find(|n| n.kind() == "function_value_parameters")?;
    let types = named_children(params)
        .into_iter()
        .map(|param| {
            if param.kind() != "parameter" {
                return None;
            }
            let ty = named_children(param)
                .into_iter()
                .find(|n| n.kind() == "user_type")?;
            let name = text(ty, source);
            if symbols.imports.contains_key(name) {
                return None;
            }
            match name {
                "String" | "kotlin.String" => Some("String"),
                "Int" | "kotlin.Int" => Some("Int"),
                "Char" | "kotlin.Char" => Some("Char"),
                _ => None,
            }
        })
        .collect::<Option<_>>()?;
    Some(KotlinMemberShape::Call(types))
}

pub(super) fn access(node: Node<'_>, source: &str) -> KotlinMemberShape {
    if node.kind() == "infix_expression" {
        return KotlinMemberShape::Unknown;
    }
    let Some(call) = node
        .parent()
        .filter(|p| p.kind() == "call_expression" && p.named_child(0) == Some(node))
    else {
        return KotlinMemberShape::Property;
    };
    let parts = named_children(call);
    let [_, args] = parts.as_slice() else {
        return KotlinMemberShape::Unknown;
    };
    if args.kind() != "value_arguments" {
        return KotlinMemberShape::Unknown;
    }
    let types = named_children(*args)
        .into_iter()
        .map(|arg| {
            if has_token(arg, "=") || has_token(arg, "*") {
                return None;
            }
            let value = arg.named_child(0)?;
            match value.kind() {
                "string_literal" | "multiline_string_literal" => Some("String"),
                "character_literal" => Some("Char"),
                "number_literal" if text(value, source).parse::<i32>().is_ok() => Some("Int"),
                _ => None,
            }
        })
        .collect::<Option<_>>();
    types.map_or(KotlinMemberShape::Unknown, KotlinMemberShape::Call)
}
