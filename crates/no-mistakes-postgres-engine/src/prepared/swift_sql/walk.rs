use super::super::assignment_type::{merge_annotation, preserve_assignment_type};
use super::super::literal_sql::CallCollector;
use super::args::bind_parameters;
use super::exprs::resolve_binding;
use super::mutations::{changed_sql, invalidate};
use super::scope::{collect_file_shadows, extract_assignable_ident, retain_unchanged};
use super::types::{Binding, ImportScope, Scope, ScopeEntry};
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

    pub(super) fn run(&mut self, root: Node<'_>) {
        let mut imports = ImportScope::default();
        collect_file_shadows(root, self.state.source, &mut imports);
        self.walk_node(root, &imports, &mut Scope::new());
    }

    pub(super) fn walk_node(&mut self, node: Node<'_>, imports: &ImportScope, scope: &mut Scope) {
        if let Some(name) = changed_sql(node, self.state.source, scope) {
            scope.remove(name);
        }
        if matches!(node.kind(), "lambda_literal" | "function_declaration") && !scope.is_empty() {
            invalidate(node, self.state.source, scope, true);
        }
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
            "ternary_expression"
            | "if_statement"
            | "guard_statement"
            | "switch_statement"
            | "do_statement"
            | "for_statement"
            | "while_statement"
            | "repeat_while_statement" => {
                let collection = node.child_by_field_name("collection");
                if let Some(expr) = collection {
                    self.walk_node(expr, imports, scope);
                }
                invalidate(node, self.state.source, scope, false);
                let mut inner = scope.clone();
                let hidden = super::scope::loop_names(node, self.state.source);
                for name in &hidden {
                    inner.remove(name);
                }
                for child in node.named_children(&mut node.walk()) {
                    if Some(child) != collection {
                        self.walk_node(child, imports, &mut inner);
                    }
                }
                for name in hidden {
                    if let Some(original) = scope.get(&name) {
                        inner.insert(name, original.clone());
                    }
                }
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
        let source = self.state.source;
        bind_parameters(node, source, imports, &mut fn_scope, &mut || {
            self.state.next_stamp()
        });
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.walk_node(child, imports, &mut fn_scope);
        }
    }

    fn walk_children(&mut self, node: Node<'_>, imports: &ImportScope, scope: &mut Scope) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.walk_node(child, imports, scope);
        }
    }

    fn walk_property_decl(&mut self, node: Node<'_>, imports: &ImportScope, scope: &mut Scope) {
        self.walk_children(node, imports, scope);
        let mut bindings: Vec<(Node<'_>, Option<&str>, Option<Node<'_>>)> = Vec::new();
        for index in 0..node.child_count() {
            let Some(child) = node.child(index) else {
                continue;
            };
            if child.kind() == "pattern" {
                bindings.push((child, None, None));
                continue;
            }
            let Some((_, declared_type, value)) = bindings.last_mut() else {
                continue;
            };
            if child.kind() == "type_annotation" {
                *declared_type = self
                    .state
                    .source
                    .get(child.byte_range())
                    .map(|raw| raw.trim_start_matches(':').trim());
            } else if child.is_named() && node.field_name_for_child(index) == Some("value") {
                *value = Some(child);
            }
        }
        for (pattern, declared_type, value) in bindings {
            let binding =
                value.and_then(|expr| resolve_binding(expr, self.state.source, imports, scope));
            let binding = match declared_type {
                Some(raw) => merge_annotation(binding, Some(raw), imports),
                None => binding,
            };
            let binding = binding.or_else(|| declared_type.map(|_| Binding::Declared));
            let name = super::scope::pattern_ident(pattern, self.state.source);
            let static_type = declared_type.map(|raw| raw.trim().to_owned());
            self.set_binding(name, binding, static_type, scope);
        }
    }

    fn walk_assignment(&mut self, node: Node<'_>, imports: &ImportScope, scope: &mut Scope) {
        let target = node
            .child_by_field_name("target")
            .or_else(|| node.named_child(0));
        if let Some(target) = target {
            self.walk_node(target, imports, scope);
        }
        let value = node
            .child_by_field_name("result")
            .or_else(|| node.named_child(1));
        let name = target.and_then(|target| extract_assignable_ident(target, self.state.source));
        let prior = name.and_then(|name| scope.get(name)).cloned();
        let binding = value.and_then(|expr| {
            self.walk_node(expr, imports, scope);
            resolve_binding(expr, self.state.source, imports, scope)
        });
        let binding = super::scope::assigned_value(node, binding);
        let binding = preserve_assignment_type(
            prior.as_ref().map(|entry| &entry.binding),
            prior
                .as_ref()
                .and_then(|entry| entry.static_type.as_deref()),
            binding,
            imports,
        );
        let static_type = prior.and_then(|entry| entry.static_type);
        let binding = binding.or_else(|| static_type.as_ref().map(|_| Binding::Declared));
        self.set_binding(name, binding, static_type, scope);
    }

    pub(super) fn set_binding(
        &mut self,
        name: Option<&str>,
        binding: Option<Binding>,
        static_type: Option<String>,
        scope: &mut Scope,
    ) {
        let Some(name) = name else {
            return;
        };
        scope.remove(name);
        if let Some(binding) = binding {
            let stamp = self.state.next_stamp();
            scope.insert(
                name.to_owned(),
                ScopeEntry {
                    binding,
                    stamp,
                    static_type,
                },
            );
        }
    }
}
