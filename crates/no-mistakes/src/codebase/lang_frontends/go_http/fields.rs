use super::env::{is_router_type, RouterState};
use std::collections::HashMap;
use tree_sitter::Node;

type Fields<'a> = HashMap<&'a str, Vec<(&'a str, RouterState)>>;

pub(super) fn declared_router(ty: &str) -> RouterState {
    match ty.trim_start_matches('*') {
        "echo.Group"
        | "gin.RouterGroup"
        | "gin.IRouter"
        | "gin.IRoutes"
        | "fiber.Router"
        | "fiber.Group" => RouterState::PartialGroup(String::new()),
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

pub(super) fn extract_receiver_type(func: Node<'_>, source: &str) -> Option<String> {
    let recv = func.child_by_field_name("receiver")?;
    let param = recv.named_child(0)?;
    let ty = param.child_by_field_name("type")?;
    Some(bare_type_name(&source[ty.byte_range()]).to_owned())
}

fn bare_type_name(raw: &str) -> &str {
    let trimmed = raw.trim().trim_start_matches('*');
    let no_args = trimmed.split('[').next().unwrap_or(trimmed);
    no_args.rsplit('.').next().unwrap_or(no_args)
}

pub(super) fn infer_expr_type(expr: Node<'_>, source: &str) -> Option<(Option<String>, String)> {
    match expr.kind() {
        "unary_expression" => {
            let op = expr.child_by_field_name("operator")?;
            if &source[op.byte_range()] == "&" {
                infer_expr_type(expr.child_by_field_name("operand")?, source)
            } else {
                None
            }
        }
        "parenthesized_expression" => {
            infer_expr_type(super::env::first_expression(expr)?, source)
        }
        "composite_literal" => {
            let ty = expr.child_by_field_name("type")?;
            let raw = source[ty.byte_range()].trim().trim_start_matches('*');
            let no_args = raw.split('[').next().unwrap_or(raw);
            match no_args.split_once('.') {
                Some((pkg, name)) => Some((Some(pkg.to_owned()), name.to_owned())),
                None => Some((None, no_args.to_owned())),
            }
        }
        _ => None,
    }
}

pub(super) fn seed_var_types(
    func: Node<'_>,
    source: &str,
) -> HashMap<String, (Option<String>, String)> {
    let mut vars = HashMap::new();
    for list in ["receiver", "parameters"]
        .into_iter()
        .filter_map(|key| func.child_by_field_name(key))
    {
        for param in list.named_children(&mut list.walk()) {
            let Some(ty) = param.child_by_field_name("type") else {
                continue;
            };
            let raw = source[ty.byte_range()].trim().trim_start_matches('*');
            let no_args = raw.split('[').next().unwrap_or(raw);
            let parsed = match no_args.split_once('.') {
                Some((pkg, name)) => (Some(pkg.to_owned()), name.to_owned()),
                None => (None, no_args.to_owned()),
            };
            for name in param.children_by_field_name("name", &mut param.walk()) {
                vars.insert(source[name.byte_range()].to_owned(), parsed.clone());
            }
        }
    }
    vars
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
