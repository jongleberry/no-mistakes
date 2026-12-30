use super::super::Declarations;
use super::{text, Node};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

#[derive(Default, Clone)]
pub(super) struct Bindings {
    pub(super) owner: Option<String>,
    pub(super) types: Arc<Declarations>,
    // A binding with no type still shadows a field or outer variable.
    pub(super) visible: HashMap<String, Option<String>>,
    pub(super) possible_clients: HashSet<String>,
    pub(super) in_aspnet_controller: bool,
}

pub(super) fn is_owner(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "class_declaration"
            | "record_declaration"
            | "struct_declaration"
            | "interface_declaration"
            | "record_struct_declaration"
    )
}

pub(super) fn type_name(raw: &str) -> Option<&str> {
    let raw = raw.trim_end_matches('?').trim_start_matches("global::");
    let short = raw.rsplit('.').next()?;
    if raw.starts_with("System.Net.Http.") || raw.starts_with("Microsoft.AspNetCore.") {
        return Some(short);
    }
    match raw {
        "var" | "dynamic" | "" => None,
        name => Some(name),
    }
}

fn declared<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    text(node.child_by_field_name("type"), source).and_then(type_name)
}

fn variables<'a>(
    node: Node<'a>,
    source: &'a str,
    mut add: impl FnMut(&'a str, Option<&'a str>, Option<Node<'a>>),
) {
    let mut cursor = node.walk();
    for decl in node
        .named_children(&mut cursor)
        .filter(|c| c.kind() == "variable_declaration")
    {
        let mut vc = decl.walk();
        for d in decl
            .named_children(&mut vc)
            .filter(|c| c.kind() == "variable_declarator")
        {
            if let Some(name) = text(
                d.child_by_field_name("name").or_else(|| d.named_child(0)),
                source,
            ) {
                let init = d.child_by_field_name("value").or_else(|| {
                    let mut c = d.walk();
                    let found = d
                        .children(&mut c)
                        .find(|tok| tok.kind() == "=")
                        .and_then(|eq| eq.next_named_sibling());
                    found
                });
                add(name, declared(decl, source), init);
            }
        }
    }
}

// Collect signatures before visiting bodies so partials and forward references
// in this syntax tree have the same meaning regardless of source order.
pub(super) fn index(node: Node<'_>, source: &str, table: &mut Declarations, prefix: &str) {
    let mut scope = prefix.to_owned();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if matches!(
            child.kind(),
            "namespace_declaration" | "file_scoped_namespace_declaration"
        ) {
            if let Some(name) = text(child.child_by_field_name("name"), source) {
                let namespace = if prefix.is_empty() {
                    name.to_owned()
                } else {
                    format!("{prefix}.{name}")
                };
                index(child, source, table, &namespace);
                if child.kind() == "file_scoped_namespace_declaration" {
                    scope = namespace;
                }
            }
        } else if is_owner(child) {
            if let Some(name) = text(child.child_by_field_name("name"), source) {
                let owner = table.declare(child.id(), &scope, name);
                let mut c = child.walk();
                for part in child.named_children(&mut c) {
                    if part.kind() == "base_list" {
                        if let Some(base) = text(part.named_child(0), source).and_then(type_name) {
                            table.inherit(&owner, base);
                        }
                    } else if part.kind() == "declaration_list" {
                        index_members(part, &owner, source, table);
                        index(part, source, table, &owner);
                    }
                }
            }
        } else if child.kind() == "declaration_list" {
            index(child, source, table, &scope);
        }
    }
}

pub(super) fn collect_declared_bindings(node: Node<'_>, source: &str, bindings: &mut Bindings) {
    if is_owner(node) {
        bindings.owner = bindings.types.owner(node.id());
        bindings.possible_clients.clear();
        bindings.visible.clear();
    }
    let mut cursor = node.walk();
    for child in node
        .named_children(&mut cursor)
        .filter(|c| c.kind() == "parameter_list")
    {
        let mut inner = child.walk();
        for p in child
            .named_children(&mut inner)
            .filter(|n| n.kind() == "parameter")
        {
            if let Some(name) = text(p.child_by_field_name("name"), source) {
                bindings.bind(name, declared(p, source));
            }
        }
    }
}

impl Bindings {
    pub(super) fn bind(&mut self, name: &str, ty: Option<&str>) {
        self.possible_clients.remove(name);
        let ty = ty.map(|t| {
            self.types
                .lookup(self.owner.as_deref(), t)
                .unwrap_or(t)
                .to_owned()
        });
        self.visible.insert(name.to_owned(), ty);
    }
}

pub(super) fn collect_foreach_binding(node: Node<'_>, source: &str, bindings: &mut Bindings) {
    if let Some(name) = text(
        node.child_by_field_name("left")
            .filter(|n| n.kind() == "identifier"),
        source,
    ) {
        bindings.bind(name, declared(node, source));
    }
}

pub(super) fn collect_var_decl_bindings(node: Node<'_>, source: &str, bindings: &mut Bindings) {
    variables(node, source, |name, ty, init| {
        let inferred = ty
            .or_else(|| init.and_then(|expr| super::factory::resolve(expr, source, bindings)))
            .map(str::to_owned);
        let possible = inferred.is_none()
            && init.is_some_and(|expr| super::factory::possible_client(expr, source, bindings));
        bindings.bind(name, inferred.as_deref());
        if possible {
            bindings.possible_clients.insert(name.to_owned());
        }
    });
}

fn index_members(part: Node<'_>, owner: &str, source: &str, table: &mut Declarations) {
    let mut mc = part.walk();
    for m in part.named_children(&mut mc) {
        match m.kind() {
            "field_declaration" => variables(m, source, |name, ty, _| {
                if let Some(ty) = ty {
                    table.add(owner, name, ty);
                }
            }),
            "property_declaration" | "method_declaration" => {
                let ty = declared(m, source)
                    .or_else(|| text(m.child_by_field_name("returns"), source).and_then(type_name));
                if let (Some(name), Some(ty)) = (text(m.child_by_field_name("name"), source), ty) {
                    table.add(owner, name, ty);
                }
            }
            _ => {}
        }
    }
}
