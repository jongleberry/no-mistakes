use super::super::literal_sql::CallCollector;
use super::scope::{collect_file_shadows, invalidate_mutations, retain_unchanged};
use super::sections::Flow;
use super::types::{annotation_binding, clean_ident, Binding, Scope, ScopeEntry, UsingScope};
use crate::EmbeddedSqlCall;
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
            let ty = param
                .child_by_field_name("type")
                .and_then(|ty| self.state.source.get(ty.byte_range()));
            let binding = ty
                .and_then(|raw| annotation_binding(raw, usings))
                .or_else(|| ty.map(|_| Binding::Declared));
            scope.remove(name);
            if let Some(binding) = binding {
                let stamp = self.next_stamp();
                scope.insert(
                    name.to_owned(),
                    ScopeEntry {
                        binding,
                        stamp,
                        static_type: ty.map(|raw| raw.trim().to_owned()),
                    },
                );
            }
        }
    }

    fn walk_function_body(&mut self, node: Node<'_>, usings: &mut UsingScope, scope: &mut Scope) {
        for child in node.named_children(&mut node.walk()) {
            if child.kind() == "constructor_initializer" {
                self.walk_expr(child, usings, scope);
            }
        }
        if let Some(body) = node.child_by_field_name("body") {
            self.walk_stmt(body, usings, scope);
        } else if let Some(expr) = node.child_by_field_name("expression") {
            self.walk_expr(expr, usings, scope);
        }
    }

    pub(super) fn walk_stmt(&mut self, node: Node<'_>, usings: &mut UsingScope, scope: &mut Scope) {
        if let Some(next) = self.statement(node, usings, scope.clone()).next {
            *scope = next;
        }
    }

    pub(super) fn statement(
        &mut self,
        node: Node<'_>,
        usings: &mut UsingScope,
        mut state: Scope,
    ) -> Flow {
        match node.kind() {
            "break_statement" => {
                return Flow {
                    next: None,
                    breaks: Some(state),
                }
            }
            "return_statement" | "throw_statement" => {
                self.walk_expr(node, usings, &mut state);
                return Flow::default();
            }
            "block"
            | "switch_section"
            | "catch_clause"
            | "using_statement"
            | "lock_statement"
            | "checked_statement"
            | "global_statement"
            | "local_declaration_statement" => {
                return self.sequence(node, usings, state);
            }
            "if_statement" | "try_statement" | "switch_statement" => {
                return self.choice(node, usings, state);
            }
            "variable_declaration" => self.walk_var_decl(node, usings, &mut state),
            "for_statement" | "foreach_statement" | "while_statement" | "do_statement" => {
                self.walk_loop(node, usings, &mut state);
            }
            "local_function_statement" => {
                invalidate_mutations(node, self.state.source, &mut state);
                let mut fn_scope = Scope::new();
                self.bind_parameters(node, usings, &mut fn_scope);
                self.walk_function_body(node, usings, &mut fn_scope);
            }
            "expression_statement" => self.walk_expr(node, usings, &mut state),
            kind if kind.ends_with("_statement") => {
                invalidate_mutations(node, self.state.source, &mut state);
                let mut inner = state.clone();
                self.walk_expr(node, usings, &mut inner);
                retain_unchanged(&mut state, &inner);
            }
            _ => self.walk_expr(node, usings, &mut state),
        }
        Flow::through(state)
    }

    fn walk_loop(&mut self, node: Node<'_>, usings: &mut UsingScope, scope: &mut Scope) {
        invalidate_mutations(node, self.state.source, scope);
        let mut inner = scope.clone();
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            let exit = self.statement(child, usings, inner);
            if let Some(stop) = exit.breaks {
                retain_unchanged(scope, &stop);
            }
            let Some(next) = exit.next else { return };
            inner = next;
        }
        retain_unchanged(scope, &inner);
    }
}
