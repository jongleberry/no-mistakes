use super::super::Declarations;
use super::{
    helpers::{prop_name, property_type_and_init, text, unwrap_type_name},
    values::resolve,
    Node,
};
use std::{collections::HashMap, sync::Arc};

#[derive(Default, Clone)]
pub(super) struct Bindings {
    pub(super) owner: Option<String>,
    pub(super) types: Arc<Declarations>,
    pub(super) wrapped_sessions: std::collections::HashSet<String>,
    pub(super) members: HashMap<String, Option<String>>,
    pub(super) visible: HashMap<String, Option<String>>,
}

pub(super) fn index(node: Node<'_>, source: &str, table: &mut Declarations, prefix: &str) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if !matches!(child.kind(), "class_declaration" | "protocol_declaration") {
            continue;
        }
        let Some(owner) = text(child.child_by_field_name("name"), source) else {
            continue;
        };
        let owner = table.declare(child.id(), prefix, owner);
        let mut c = child.walk();
        for part in child.named_children(&mut c) {
            if part.kind() == "inheritance_specifier" {
                if let Some(base) = text(part.child_by_field_name("inherits_from"), source) {
                    table.inherit(&owner, base);
                }
            }
        }
        let Some(body) = child.child_by_field_name("body") else {
            continue;
        };
        let mut c = body.walk();
        for prop in body.named_children(&mut c) {
            if matches!(
                prop.kind(),
                "property_declaration" | "protocol_property_declaration"
            ) {
                let (ty, init) = property_type_and_init(prop, source);
                let ty =
                    ty.or_else(|| init.and_then(|expr| super::values::constructor(expr, source)));
                if let (Some(name), Some(ty)) = (prop_name(prop, source), ty) {
                    table.add(&owner, name, ty);
                }
            }
        }
        index(body, source, table, &owner);
    }
}

pub(super) fn collect_scope_bindings(node: Node<'_>, source: &str, env: &mut Bindings) {
    if matches!(node.kind(), "class_declaration" | "protocol_declaration") {
        if env.owner.is_some() {
            env.visible.clear();
            env.wrapped_sessions.clear();
        }
        env.members.clear();
        env.owner = env.types.owner(node.id());
    }
    let mut bc = node.walk();
    for bound in node.children_by_field_name("bound_identifier", &mut bc) {
        if let Some(name) = text(Some(bound), source) {
            let ty = bound
                .next_sibling()
                .filter(|s| s.kind() == "=")
                .and_then(|eq| eq.next_named_sibling())
                .and_then(|expr| resolve(expr, source, env));
            env.bind(name, ty.map(str::to_owned));
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "parameter" | "lambda_parameter" => {
                let mut pc = child.walk();
                let (mut name, mut ty) = (None, None);
                for part in child.named_children(&mut pc) {
                    if part.kind() == "simple_identifier" {
                        name = text(Some(part), source);
                    } else if let Some(found) = unwrap_type_name(part, source) {
                        ty = Some(found);
                    }
                }
                if let Some(name) = name {
                    env.bind(name, ty.map(str::to_owned));
                }
            }
            "lambda_function_type" | "lambda_function_type_parameters" => {
                collect_scope_bindings(child, source, env);
            }
            "class_body" => {
                let mut cc = child.walk();
                for member in child
                    .named_children(&mut cc)
                    .filter(|m| m.kind() == "property_declaration")
                {
                    record_property_binding(member, source, env, true);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn record_property_binding(
    node: Node<'_>,
    source: &str,
    env: &mut Bindings,
    is_member: bool,
) {
    let Some(name) = prop_name(node, source) else {
        return;
    };
    let (ty, init) = property_type_and_init(node, source);
    let ty = ty
        .or_else(|| init.and_then(|expr| resolve(expr, source, env)))
        .map(str::to_owned);
    let wrapped =
        ty.is_none() && init.is_some_and(|expr| super::takes_url_session(expr, source, env));
    if is_member {
        let resolved = ty.clone().map(|n| {
            env.types
                .lookup(env.owner.as_deref(), &n)
                .map_or(n, str::to_owned)
        });
        env.members.insert(name.to_owned(), resolved);
    }
    env.bind(name, ty);
    if wrapped {
        env.wrapped_sessions.insert(name.to_owned());
    }
}

impl Bindings {
    fn bind(&mut self, name: &str, ty: Option<String>) {
        let ty = ty.map(|name| {
            self.types
                .lookup(self.owner.as_deref(), &name)
                .map_or(name, str::to_owned)
        });
        self.wrapped_sessions.remove(name);
        self.visible.insert(name.to_owned(), ty);
    }
}
