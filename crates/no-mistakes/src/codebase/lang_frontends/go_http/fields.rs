use super::env::{is_router_type, RouterState};
use std::collections::HashMap;
use tree_sitter::Node;

type Fields<'a> = HashMap<&'a str, Vec<(&'a str, RouterState)>>;

pub(super) fn declared_router(ty: &str) -> RouterState {
    match ty.trim_start_matches('*') {
        "echo.Group" | "gin.RouterGroup" | "gin.IRouter" | "gin.IRoutes" | "fiber.Router" => {
            RouterState::PartialGroup(String::new())
        }
        _ if is_router_type(ty) => RouterState::Prefix(String::new()),
        _ => RouterState::NotRouter,
    }
}

pub(super) fn collect<'a>(root: Node<'_>, source: &'a str) -> Fields<'a> {
    let mut fields = Fields::new();
    for decl in root
        .named_children(&mut root.walk())
        .filter(|n| n.kind() == "type_declaration")
    {
        for spec in decl.named_children(&mut decl.walk()) {
            let (Some(name), Some(ty)) = (
                spec.child_by_field_name("name"),
                spec.child_by_field_name("type"),
            ) else {
                continue;
            };
            let Some(body) = ty
                .named_child(0)
                .filter(|n| n.kind() == "field_declaration_list")
            else {
                continue;
            };
            let members = fields.entry(&source[name.byte_range()]).or_default();
            for field in body.named_children(&mut body.walk()) {
                let Some(kind) = field.child_by_field_name("type") else {
                    continue;
                };
                for member in field.children_by_field_name("name", &mut field.walk()) {
                    let state = declared_router(&source[kind.byte_range()]);
                    members.push((&source[member.byte_range()], state));
                }
            }
        }
    }
    fields
}

pub(super) fn seed(
    func: Node<'_>,
    source: &str,
    fields: &Fields<'_>,
    env: &mut HashMap<String, RouterState>,
) {
    for list in ["receiver", "parameters"]
        .into_iter()
        .filter_map(|key| func.child_by_field_name(key))
    {
        for param in list.named_children(&mut list.walk()) {
            let Some(ty) = param.child_by_field_name("type") else {
                continue;
            };
            let Some(members) = fields.get(source[ty.byte_range()].trim_start_matches('*')) else {
                continue;
            };
            for name in param.children_by_field_name("name", &mut param.walk()) {
                for (field, state) in members {
                    env.insert(
                        format!("{}.{field}", &source[name.byte_range()]),
                        state.clone(),
                    );
                }
            }
        }
    }
}
