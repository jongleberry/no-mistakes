use super::super::Declarations;
use super::{text, Node};
use std::{collections::HashMap, sync::Arc};

#[derive(Default, Clone)]
pub(super) struct Bindings {
    pub(super) owner: Option<String>,
    pub(super) types: Arc<Declarations>,
    // A binding with no type still shadows a field or outer variable.
    pub(super) visible: HashMap<String, Option<String>>,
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
    match raw.trim_end_matches('?').rsplit(['.', ':']).next()? {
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
            if let Some(name) = text(d.child_by_field_name("name").or_else(|| d.named_child(0)), source) {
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
pub(super) fn index(node: Node<'_>, source: &str, table: &mut Declarations) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if is_owner(child) {
            if let Some(owner) = text(child.child_by_field_name("name"), source) {
                let mut c = child.walk();
                for part in child.named_children(&mut c) {
                    if part.kind() == "base_list" {
                        if let Some(base) = text(part.named_child(0), source).and_then(type_name) {
                            table.inherit(owner, base);
                        }
                    } else if part.kind() == "declaration_list" {
                        index_members(part, owner, source, table);
                        index(part, source, table);
                    }
                }
            }
        } else if matches!(
            child.kind(),
            "namespace_declaration" | "file_scoped_namespace_declaration" | "declaration_list"
        ) {
            index(child, source, table);
        }
    }
}

pub(super) fn collect_declared_bindings(node: Node<'_>, source: &str, bindings: &mut Bindings) {
    if is_owner(node) {
        bindings.owner = text(node.child_by_field_name("name"), source).map(str::to_owned);
        bindings.visible.clear();
    }
    let mut cursor = node.walk();
    for child in node
        .named_children(&mut cursor)
        .filter(|c| c.kind() == "parameter_list")
    {
        let mut inner = child.walk();
        for p in child.named_children(&mut inner).filter(|n| n.kind() == "parameter") {
            if let Some(name) = text(p.child_by_field_name("name"), source) {
                bindings.bind(name, declared(p, source));
            }
        }
    }
}

impl Bindings {
    pub(super) fn bind(&mut self, name: &str, ty: Option<&str>) {
        self.visible.insert(name.to_owned(), ty.map(str::to_owned));
    }
}

pub(super) fn collect_var_decl_bindings(node: Node<'_>, source: &str, bindings: &mut Bindings) {
    variables(node, source, |name, ty, init| {
        let inferred = ty
            .or_else(|| init.and_then(|expr| super::factory::resolve(expr, source, bindings)))
            .map(str::to_owned);
        bindings.visible.insert(name.to_owned(), inferred);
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
