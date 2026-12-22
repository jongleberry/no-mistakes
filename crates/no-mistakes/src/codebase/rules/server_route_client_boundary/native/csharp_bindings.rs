use super::factory::{is_http_client_init, is_http_factory_receiver, unknown_client};
use super::helpers::{
    is_builder_expr, is_builder_type, is_router_expr, is_router_type, is_short_type,
    text,
};
use std::collections::HashSet;
use tree_sitter::Node;

#[derive(Default, Clone)]
pub(super) struct Bindings {
    pub(super) static_clients: HashSet<String>,
    pub(super) owner: Option<String>,
    pub(super) members: Names,
    pub(super) visible: Names,
    pub(super) in_aspnet_controller: bool,
}

#[derive(Default, Clone)]
pub(super) struct Names {
    pub(super) peers: HashSet<String>,
    pub(super) declared: HashSet<String>,
    pub(super) unknown_clients: HashSet<String>,
    pub(super) clients: HashSet<String>,
    pub(super) factories: HashSet<String>,
    pub(super) routers: HashSet<String>,
    pub(super) unresolved_calls: HashSet<String>,
    pub(super) applications: HashSet<String>,
    pub(super) builders: HashSet<String>,
}

impl Bindings {
    pub(super) fn remove_all(&mut self, name: &str) {
        self.visible.peers.remove(name);
        self.visible.declared.remove(name);
        self.visible.clients.remove(name);
        self.visible.unknown_clients.remove(name);
        self.visible.factories.remove(name);
        self.visible.routers.remove(name);
        self.visible.builders.remove(name);
        self.visible.applications.remove(name);
        self.visible.unresolved_calls.remove(name);
    }

    pub(super) fn set_client(&mut self, name: &str) {
        self.remove_all(name);
        self.visible.clients.insert(name.to_string());
    }

    pub(super) fn set_factory(&mut self, name: &str) {
        self.remove_all(name);
        self.visible.factories.insert(name.to_string());
    }

    pub(super) fn set_router(&mut self, name: &str) {
        self.remove_all(name);
        self.visible.routers.insert(name.to_string());
    }

    pub(super) fn set_builder(&mut self, name: &str) {
        self.remove_all(name);
        self.visible.builders.insert(name.to_string());
    }
}

pub(super) fn collect_declared_bindings(node: Node<'_>, source: &str, bindings: &mut Bindings) {
    if matches!(node.kind(), "class_declaration" | "record_declaration") {
        bindings.owner = text(node.child_by_field_name("name"), source).map(str::to_owned);
        bindings.static_clients.clear();
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        let mut inner = child.walk();
        match child.kind() {
            "parameter_list" => {
                for p in child.named_children(&mut inner).filter(|n| n.kind() == "parameter") {
                    if let Some(name) = text(p.child_by_field_name("name"), source) {
                        classify_typed(name, p.child_by_field_name("type"), source, bindings);
                    }
                }
            }
            "declaration_list" => {
                let parameters = std::mem::take(&mut bindings.visible);
                for m in child.named_children(&mut inner) {
                    if m.kind() == "field_declaration" {
                        collect_var_decl_bindings(m, source, bindings);
                    } else if m.kind() == "property_declaration" {
                        if let Some(name) = text(m.child_by_field_name("name"), source) {
                            classify_typed(name, m.child_by_field_name("type"), source, bindings);
                        }
                    }
                }
                bindings.members.clone_from(&bindings.visible);
                bindings.visible.peers.extend(parameters.peers);
                bindings.visible.declared.extend(parameters.declared);
                bindings.visible.clients.extend(parameters.clients);
                bindings.visible.factories.extend(parameters.factories);
                bindings.visible.routers.extend(parameters.routers);
                bindings.visible.builders.extend(parameters.builders);
                bindings.visible.applications.extend(parameters.applications);
            }
            _ => {}
        }
    }
}

pub(super) fn classify_typed(name: &str, ty: Option<Node<'_>>, source: &str, bindings: &mut Bindings) {
    if is_short_type(ty, source, "HttpClient") {
        bindings.set_client(name);
    } else if is_short_type(ty, source, "IHttpClientFactory") {
        bindings.set_factory(name);
    } else if is_short_type(ty, source, "IApplicationBuilder") {
        bindings.remove_all(name);
        bindings.visible.applications.insert(name.to_owned());
    } else if is_router_type(ty, source) {
        bindings.set_router(name);
    } else if is_builder_type(ty, source) {
        bindings.set_builder(name);
    } else {
        bindings.remove_all(name);
    }
    record_type(name, ty, source, bindings);
}

fn record_type(name: &str, ty: Option<Node<'_>>, source: &str, bindings: &mut Bindings) {
    if bindings.owner.as_deref().is_some_and(|owner| is_short_type(ty, source, owner)) {
        bindings.visible.peers.insert(name.to_owned());
    }
    bindings.visible.declared.insert(name.to_owned());
}

pub(super) fn collect_var_decl_bindings(node: Node<'_>, source: &str, bindings: &mut Bindings) {
    let mut cursor = node.walk();
    for decl in node.named_children(&mut cursor).filter(|c| c.kind() == "variable_declaration") {
        let ty = decl.child_by_field_name("type");
        let mut vc = decl.walk();
        for d in decl.named_children(&mut vc).filter(|c| c.kind() == "variable_declarator") {
            let Some(name) = text(d.child_by_field_name("name").or_else(|| d.named_child(0)), source)
            else {
                continue;
            };
            let init = d.child_by_field_name("value").or_else(|| {
                let mut c = d.walk();
                let found = d
                    .children(&mut c)
                    .find(|tok| tok.kind() == "=")
                    .and_then(|eq| eq.next_named_sibling());
                found
            });
            if is_short_type(ty, source, "HttpClient")
                || init.is_some_and(|c| is_http_client_init(c, source, bindings))
            {
                bindings.set_client(name);
            } else if is_short_type(ty, source, "IHttpClientFactory")
                || init.is_some_and(|c| is_http_factory_receiver(c, source, bindings))
            {
                bindings.set_factory(name);
            } else if is_router_type(ty, source)
                || init.is_some_and(|c| is_router_expr(c, source, bindings))
            {
                bindings.set_router(name);
            } else if is_builder_type(ty, source)
                || init.is_some_and(|c| is_builder_expr(c, source, bindings))
            {
                bindings.set_builder(name);
            } else if is_short_type(ty, source, "var")
                && init.is_some_and(|n| unknown_client(n, source, bindings))
            {
                bindings.remove_all(name);
                bindings.visible.unknown_clients.insert(name.to_owned());
            } else if is_short_type(ty, source, "var")
                && init.is_some_and(|call| {
                    call.kind() == "invocation_expression"
                        && call.child_by_field_name("function").is_some_and(|f| {
                            // CreateClient on an unrelated factory was already classified above.
                            matches!(f.kind(), "identifier" | "member_access_expression")
                                && text(f.child_by_field_name("name"), source) != Some("CreateClient")
                        })
                })
            {
                bindings.remove_all(name);
                bindings.visible.unresolved_calls.insert(name.to_owned());
            } else {
                bindings.remove_all(name);
            }
            if !is_short_type(ty, source, "var")
                || init.is_some_and(|n| n.kind() == "object_creation_expression")
            {
                let declared = if is_short_type(ty, source, "var") {
                    init.and_then(|n| n.child_by_field_name("type"))
                } else { ty };
                record_type(name, declared, source, bindings);
                if node.kind() == "field_declaration" && bindings.visible.clients.contains(name)
                    && node.children(&mut node.walk()).any(|c| text(Some(c), source) == Some("static"))
                {
                    bindings.static_clients.insert(name.to_owned());
                }
            }
        }
    }
}
