use super::args::bind_parameters;
use super::exprs::resolve_binding;
use super::scope::{
    collect_file_shadows, collect_mutations, extract_assignable_ident, retain_unchanged,
};
use super::types::{Binding, ImportScope, Scope};
use crate::EmbeddedSqlCall;
use std::collections::BTreeSet;
use tree_sitter::Node;

pub(super) struct Collector<'a> {
    pub(super) source: &'a str,
    pub(super) calls: Vec<EmbeddedSqlCall>,
    stamp: u32,
}

impl<'a> Collector<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            source,
            calls: Vec::new(),
            stamp: 0,
        }
    }

    pub(super) fn into_calls(self) -> Vec<EmbeddedSqlCall> {
        self.calls
    }

    pub(super) fn run(&mut self, root: Node<'_>) {
        let mut imports = ImportScope::default();
        collect_file_shadows(root, self.source, &mut imports);
        self.walk_node(root, &imports, &mut Scope::new());
    }

    fn next_stamp(&mut self) -> u32 {
        self.stamp = self.stamp.wrapping_add(1);
        self.stamp
    }

    pub(super) fn walk_node(&mut self, node: Node<'_>, imports: &ImportScope, scope: &mut Scope) {
        match node.kind() {
            "function_declaration" | "init_declaration" => self.walk_function(node, imports),
            "class_declaration" | "protocol_declaration" => {
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    if matches!(
                        child.kind(),
                        "class_body" | "enum_class_body" | "protocol_body"
                    ) {
                        self.walk_children(child, imports, &mut Scope::new());
                    }
                }
            }
            "property_declaration" => self.walk_property_decl(node, imports, scope),
            "assignment" => self.walk_assignment(node, imports, scope),
            "call_expression" => self.walk_call(node, imports, scope),
            "lambda_literal" => self.walk_lambda(node, None, imports, scope),
            "if_statement"
            | "guard_statement"
            | "switch_statement"
            | "do_statement"
            | "for_statement"
            | "while_statement"
            | "repeat_while_statement" => {
                let mut mutated = BTreeSet::new();
                collect_mutations(node, self.source, &mut mutated);
                for name in &mutated {
                    scope.remove(name);
                }
                let mut inner = scope.clone();
                self.walk_children(node, imports, &mut inner);
                retain_unchanged(scope, &inner);
            }
            "statements" => {
                let mut inner = scope.clone();
                self.walk_children(node, imports, &mut inner);
                retain_unchanged(scope, &inner);
            }
            _ => self.walk_children(node, imports, scope),
        }
    }

    fn walk_function(&mut self, node: Node<'_>, imports: &ImportScope) {
        let mut fn_scope = Scope::new();
        let mut stamp = self.stamp;
        bind_parameters(node, self.source, imports, &mut fn_scope, &mut || {
            stamp = stamp.wrapping_add(1);
            stamp
        });
        self.stamp = stamp;
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "function_body" {
                self.walk_children(child, imports, &mut fn_scope);
            }
        }
    }

    fn walk_children(&mut self, node: Node<'_>, imports: &ImportScope, scope: &mut Scope) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.walk_node(child, imports, scope);
        }
    }

    fn walk_property_decl(&mut self, node: Node<'_>, imports: &ImportScope, scope: &mut Scope) {
        let mut cursor = node.walk();
        let children: Vec<_> = node.named_children(&mut cursor).collect();
        let name = super::scope::pattern_ident(&children, self.source);
        let value = children.last().copied().filter(|last| {
            !matches!(
                last.kind(),
                "pattern" | "type_annotation" | "value_binding_pattern" | "modifiers"
            )
        });
        let binding = value.and_then(|expr| {
            self.walk_node(expr, imports, scope);
            resolve_binding(expr, self.source, imports, scope)
        });
        self.set_binding(name, binding, scope);
    }

    fn walk_assignment(&mut self, node: Node<'_>, imports: &ImportScope, scope: &mut Scope) {
        let target = node
            .child_by_field_name("target")
            .or_else(|| node.named_child(0));
        let value = node
            .child_by_field_name("result")
            .or_else(|| node.named_child(1));
        let binding = value.and_then(|expr| {
            self.walk_node(expr, imports, scope);
            resolve_binding(expr, self.source, imports, scope)
        });
        let name = target.and_then(|target| extract_assignable_ident(target, self.source));
        self.set_binding(name, binding, scope);
    }

    pub(super) fn set_binding(
        &mut self,
        name: Option<&str>,
        binding: Option<Binding>,
        scope: &mut Scope,
    ) {
        let Some(name) = name else {
            return;
        };
        scope.remove(name);
        if let Some(binding) = binding {
            let stamp = self.next_stamp();
            scope.insert(name.to_owned(), (binding, stamp));
        }
    }
}
