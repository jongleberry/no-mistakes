use super::super::literal_sql::CallCollector;
use super::scope::{collect_file_shadows, collect_mutations, retain_unchanged};
use super::types::{clean_ident, Binding, NpgsqlType, Scope, UsingScope};
use crate::EmbeddedSqlCall;
use std::collections::BTreeSet;
use tree_sitter::Node;

pub(super) struct Collector<'a> {
    pub(super) state: CallCollector<'a>,
}

impl<'a> Collector<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            state: CallCollector::new(source),
        }
    }

    pub(super) fn into_calls(self) -> Vec<EmbeddedSqlCall> {
        self.state.into_calls()
    }

    pub(super) fn run(&mut self, root: Node<'_>) {
        let mut usings = UsingScope::default();
        collect_file_shadows(root, self.state.source, &mut usings);
        self.walk_container(root, &mut usings, &mut Scope::new());
    }

    pub(super) fn next_stamp(&mut self) -> u32 {
        self.state.next_stamp()
    }

    fn walk_container(&mut self, node: Node<'_>, usings: &mut UsingScope, scope: &mut Scope) {
        let saved_usings = usings.clone();
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            match child.kind() {
                "using_directive" => usings.record_using(child, self.state.source),
                "namespace_declaration"
                | "file_scoped_namespace_declaration"
                | "declaration_list"
                | "class_declaration"
                | "struct_declaration"
                | "record_declaration"
                | "interface_declaration" => {
                    self.walk_container(child, usings, &mut Scope::new());
                }
                "method_declaration"
                | "constructor_declaration"
                | "local_function_statement"
                | "accessor_declaration" => {
                    let mut fn_scope = Scope::new();
                    self.bind_parameters(child, usings, &mut fn_scope);
                    self.walk_function_body(child, usings, &mut fn_scope);
                }
                _ => self.walk_stmt(child, usings, scope),
            }
        }
        *usings = saved_usings;
    }

    fn bind_parameters(&mut self, node: Node<'_>, usings: &UsingScope, scope: &mut Scope) {
        let Some(params) = node.child_by_field_name("parameters") else {
            return;
        };
        let mut cursor = params.walk();
        for param in params
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "parameter")
        {
            let Some(name_node) = param.child_by_field_name("name") else {
                continue;
            };
            let name = clean_ident(
                self.state
                    .source
                    .get(name_node.byte_range())
                    .unwrap_or_default(),
            );
            if name.is_empty() {
                continue;
            }
            let binding = param
                .child_by_field_name("type")
                .and_then(|ty| self.state.source.get(ty.byte_range()))
                .and_then(|raw| usings.resolve_type(raw))
                .and_then(|kind| match kind {
                    NpgsqlType::Connection => Some(Binding::Connection),
                    NpgsqlType::DataSource => Some(Binding::DataSource),
                    NpgsqlType::Transaction => Some(Binding::Transaction),
                    NpgsqlType::Command => None,
                });
            scope.remove(name);
            if let Some(binding) = binding {
                let stamp = self.next_stamp();
                scope.insert(name.to_owned(), (binding, stamp));
            }
        }
    }

    fn walk_function_body(&mut self, node: Node<'_>, usings: &mut UsingScope, scope: &mut Scope) {
        if let Some(body) = node.child_by_field_name("body") {
            self.walk_stmt(body, usings, scope);
        } else if let Some(expr) = node.child_by_field_name("expression") {
            self.walk_expr(expr, usings, scope);
        }
    }

    pub(super) fn walk_stmt(&mut self, node: Node<'_>, usings: &mut UsingScope, scope: &mut Scope) {
        match node.kind() {
            "block" => {
                let mut inner = scope.clone();
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    self.walk_stmt(child, usings, &mut inner);
                }
                retain_unchanged(scope, &inner);
            }
            "local_declaration_statement" => {
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    if child.kind() == "variable_declaration" {
                        self.walk_var_decl(child, usings, scope);
                    }
                }
            }
            "using_statement" => self.walk_using_stmt(node, usings, scope),
            "if_statement" => self.walk_if(node, usings, scope),
            "for_statement" | "foreach_statement" | "while_statement" | "do_statement" => {
                self.walk_loop(node, usings, scope);
            }
            "try_statement" | "switch_statement" => self.walk_try_or_switch(node, usings, scope),
            "local_function_statement" => {
                let mut fn_scope = Scope::new();
                self.bind_parameters(node, usings, &mut fn_scope);
                self.walk_function_body(node, usings, &mut fn_scope);
            }
            _ => self.walk_expr(node, usings, scope),
        }
    }

    fn walk_using_stmt(&mut self, node: Node<'_>, usings: &mut UsingScope, scope: &mut Scope) {
        let mut inner = scope.clone();
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "variable_declaration" {
                self.walk_var_decl(child, usings, &mut inner);
            } else if child.kind() == "block" || Some(child) == node.child_by_field_name("body") {
                self.walk_stmt(child, usings, &mut inner);
            } else {
                self.walk_expr(child, usings, &mut inner);
            }
        }
        retain_unchanged(scope, &inner);
    }

    fn walk_try_or_switch(&mut self, node: Node<'_>, usings: &mut UsingScope, scope: &mut Scope) {
        let mut mutated = BTreeSet::new();
        collect_mutations(node, self.state.source, &mut mutated);
        for name in &mutated {
            scope.remove(name);
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            let mut branch = scope.clone();
            self.walk_stmt(child, usings, &mut branch);
        }
    }

    fn walk_if(&mut self, node: Node<'_>, usings: &mut UsingScope, scope: &mut Scope) {
        if let Some(cond) = node.child_by_field_name("condition") {
            self.walk_expr(cond, usings, scope);
        }
        let mut consequence_scope = scope.clone();
        if let Some(consequence) = node.child_by_field_name("consequence") {
            self.walk_stmt(consequence, usings, &mut consequence_scope);
        }
        if let Some(alternative) = node.child_by_field_name("alternative") {
            let mut alt_scope = scope.clone();
            self.walk_stmt(alternative, usings, &mut alt_scope);
            scope.retain(|name, proof| {
                consequence_scope.get(name) == Some(proof) && alt_scope.get(name) == Some(proof)
            });
        } else {
            retain_unchanged(scope, &consequence_scope);
        }
    }

    fn walk_loop(&mut self, node: Node<'_>, usings: &mut UsingScope, scope: &mut Scope) {
        let mut mutated = BTreeSet::new();
        collect_mutations(node, self.state.source, &mut mutated);
        for name in &mutated {
            scope.remove(name);
        }
        let mut inner = scope.clone();
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.walk_stmt(child, usings, &mut inner);
        }
    }
}
