use super::kafka_csharp_types::{clean_ident, infer_var_type, text, type_allowed, unwrap_receiver};
use crate::fx::{fx_map, FxHashMap};
use tree_sitter::Node;

struct Scope<'a> {
    is_member: bool,
    bindings: FxHashMap<&'a str, Option<&'a str>>,
}

pub(super) struct ScopeStack<'a> {
    scopes: Vec<Scope<'a>>,
}

impl<'a> ScopeStack<'a> {
    pub(super) fn new() -> Self {
        Self {
            scopes: vec![Scope {
                is_member: false,
                bindings: fx_map(),
            }],
        }
    }

    pub(super) fn push_local(&mut self) {
        self.scopes.push(Scope {
            is_member: false,
            bindings: fx_map(),
        });
    }

    pub(super) fn pop(&mut self) {
        self.scopes.pop();
    }

    pub(super) fn push_type(&mut self, node: Node<'a>, source: &'a str) {
        self.scopes.push(Scope {
            is_member: true,
            bindings: fx_map(),
        });
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "parameter_list" {
                self.bind_parameter_list(child, source);
            }
        }
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut bc = body.walk();
        for member in body.named_children(&mut bc) {
            match member.kind() {
                "field_declaration" | "event_field_declaration" => {
                    let mut fc = member.walk();
                    for child in member.named_children(&mut fc) {
                        if child.kind() == "variable_declaration" {
                            self.bind_var_decl(child, source);
                        }
                    }
                }
                "property_declaration" => self.bind_typed_node(member, source),
                _ => {}
            }
        }
    }

    pub(super) fn push_callable(&mut self, node: Node<'a>, source: &'a str) {
        self.push_local();
        let mut cursor = node.walk();
        for child in node.children_by_field_name("parameters", &mut cursor) {
            match child.kind() {
                "parameter_list" => self.bind_parameter_list(child, source),
                "implicit_parameter" => self.bind(text(child, source), None),
                _ => {}
            }
        }
    }

    fn bind_var_decl(&mut self, node: Node<'a>, source: &'a str) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "variable_declarator" {
                self.bind_declarator(node, child, source);
            }
        }
    }

    pub(super) fn bind_declarator(&mut self, node: Node<'a>, child: Node<'a>, source: &'a str) {
        let (Some(ty), Some(name)) = (
            node.child_by_field_name("type"),
            child.child_by_field_name("name"),
        ) else {
            return;
        };
        let resolved = match text(ty, source).trim() {
            "var" => infer_var_type(child, source),
            ty => Some(ty),
        };
        self.bind(text(name, source), resolved);
    }

    pub(super) fn bind_typed_node(&mut self, node: Node<'a>, source: &'a str) {
        if let Some(name) = node.child_by_field_name("name") {
            let ty = node.child_by_field_name("type").map(|t| text(t, source));
            self.bind(text(name, source), ty);
        }
    }

    pub(super) fn bind_foreach(&mut self, node: Node<'a>, source: &'a str) {
        let ty = node.child_by_field_name("type").map(|t| text(t, source));
        let Some(left) = node.child_by_field_name("left") else {
            return;
        };
        if left.kind() == "identifier" {
            self.bind(text(left, source), ty);
        } else {
            self.bind_pattern_names(left, source);
        }
    }

    fn bind_pattern_names(&mut self, node: Node<'a>, source: &'a str) {
        match node.kind() {
            "identifier" => self.bind(text(node, source), None),
            "declaration_expression" if node.child_by_field_name("name").is_some() => {
                self.bind_typed_node(node, source);
            }
            _ => {
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    self.bind_pattern_names(child, source);
                }
            }
        }
    }

    fn bind_parameter_list(&mut self, params: Node<'a>, source: &'a str) {
        let mut cursor = params.walk();
        for param in params.named_children(&mut cursor) {
            if param.kind() == "parameter" {
                self.bind_typed_node(param, source);
            }
        }
    }

    fn bind(&mut self, raw_name: &'a str, ty: Option<&'a str>) {
        let name = clean_ident(raw_name);
        if name.is_empty() || name == "_" {
            return;
        }
        let normalized = ty.map(str::trim).filter(|t| !t.is_empty() && *t != "var");
        if let Some(scope) = self.scopes.last_mut() {
            scope.bindings.insert(name, normalized);
        }
    }

    pub(super) fn receiver_allowed(
        &self,
        receiver: Node<'_>,
        source: &str,
        expected: &str,
    ) -> bool {
        let recv = unwrap_receiver(receiver, source);
        let ty = match recv.kind() {
            "identifier" => self.lookup_lexical(clean_ident(text(recv, source))),
            "member_access_expression" => {
                let expr = recv.child_by_field_name("expression");
                let name = recv.child_by_field_name("name");
                match (expr, name) {
                    (Some(e), Some(n)) if matches!(e.kind(), "this" | "this_expression") => {
                        self.lookup_member(clean_ident(text(n, source)))
                    }
                    _ => None,
                }
            }
            "object_creation_expression" | "cast_expression" => recv
                .child_by_field_name("type")
                .map(|n| text(n, source).trim()),
            "as_expression" => recv
                .child_by_field_name("right")
                .map(|n| text(n, source).trim()),
            _ => None,
        };
        ty.is_none_or(|t| type_allowed(t, expected))
    }

    fn lookup_lexical(&self, name: &str) -> Option<&'a str> {
        self.scopes
            .iter()
            .rev()
            .find(|scope| scope.bindings.contains_key(name))
            .and_then(|scope| scope.bindings.get(name).copied().flatten())
    }

    fn lookup_member(&self, name: &str) -> Option<&'a str> {
        self.scopes
            .iter()
            .rev()
            .find(|scope| scope.is_member)
            .and_then(|scope| scope.bindings.get(name).copied().flatten())
    }
}
