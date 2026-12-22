use super::exprs::{executed_call, resolve_binding, unwrap_expr};
use super::scope::remove_lambda_params;
use super::types::{clean_ident, type_tail, Binding, Scope, ScopeEntry, UsingScope};
use super::walk::Collector;
use tree_sitter::Node;

impl Collector<'_> {
    pub(super) fn walk_var_decl(&mut self, node: Node<'_>, usings: &UsingScope, scope: &mut Scope) {
        let declared_type = node
            .child_by_field_name("type")
            .and_then(|ty| self.state.source.get(ty.byte_range()));
        let annotation_type = declared_type.filter(|raw| type_tail(raw) != "var");
        let mut cursor = node.walk();
        for declarator in node
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "variable_declarator")
        {
            let Some(name_node) = declarator.child_by_field_name("name") else {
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
            let init = declarator_initializer(declarator, name_node);
            let binding = init.and_then(|expr| {
                self.walk_expr(expr, usings, scope);
                resolve_binding(expr, annotation_type, self.state.source, usings, scope)
            });
            let static_type =
                declaration_static_type(declared_type, init, self.state.source, scope);
            let binding = binding.or_else(|| static_type.as_ref().map(|_| Binding::Declared));
            scope.remove(name);
            if let Some(binding) = binding {
                let stamp = self.next_stamp();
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

    pub(super) fn walk_expr(&mut self, node: Node<'_>, usings: &UsingScope, scope: &mut Scope) {
        if matches!(
            node.kind(),
            "attribute_list" | "attribute" | "preproc_if_in_attribute_list"
        ) {
            return;
        }
        if super::scope::by_reference(node) {
            super::scope::invalidate_mutations(node, self.state.source, scope);
        }
        match node.kind() {
            "conditional_expression" | "switch_expression" => {
                self.walk_choice(node, &mut usings.clone(), scope);
            }
            "invocation_expression" => {
                self.uncertain.invalidate(scope);
                if let Some(call) = executed_call(node, self.state.source, usings, scope) {
                    #[cfg(test)]
                    assert!(
                        self.state.calls.iter().all(|prior| prior.execution_range
                            != (node.start_byte() as u32, node.end_byte() as u32)),
                        "duplicate executor visit at {:?}",
                        node.range()
                    );
                    self.state.calls.extend(call);
                }
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    self.walk_expr(child, usings, scope);
                }
            }
            "assignment_expression" => {
                let Some(left) = node.child_by_field_name("left") else {
                    return;
                };
                let Some(right) = node.child_by_field_name("right") else {
                    return;
                };
                self.walk_expr(left, usings, scope);
                self.walk_expr(right, usings, scope);
                let simple = node
                    .child_by_field_name("operator")
                    .is_some_and(|op| op.kind() == "=");
                self.apply_assignment(left, right, simple, usings, scope);
            }
            "lambda_expression" | "anonymous_method_expression" => {
                let mut lambda_scope = scope.clone();
                // A captured command can change before invocation. Keep its type
                // so execution is still reported, but require fresh SQL proof.
                for entry in lambda_scope.values_mut() {
                    if let Binding::Command(command) = &mut entry.binding {
                        command.sql = vec![None];
                    }
                }
                if let Some(params) = node.child_by_field_name("parameters") {
                    remove_lambda_params(params, self.state.source, &mut lambda_scope);
                }
                // Delegates can escape, so execution order is not proven.
                super::scope::invalidate_mutations(node, self.state.source, scope);
                let mut cursor = node.walk();
                let body = node.child_by_field_name("body").or_else(|| {
                    node.named_children(&mut cursor)
                        .find(|child| child.kind() == "block")
                });
                if let Some(body) = body {
                    self.walk_stmt(body, &mut usings.clone(), &mut lambda_scope);
                }
            }
            _ => {
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    self.walk_expr(child, usings, scope);
                }
            }
        }
    }
}

fn declaration_static_type(
    declared_type: Option<&str>,
    init: Option<Node<'_>>,
    source: &str,
    scope: &Scope,
) -> Option<String> {
    let declared_tail = declared_type.map(type_tail);
    if declared_tail.as_deref() == Some("dynamic") {
        return None;
    }
    if declared_tail.is_some_and(|tail| tail != "var") {
        return declared_type.map(|raw| raw.trim().to_owned());
    }
    let init = unwrap_expr(init?, source);
    match init.kind() {
        "object_creation_expression" => init
            .child_by_field_name("type")
            .and_then(|ty| source.get(ty.byte_range()))
            .map(|raw| raw.trim().to_owned()),
        "identifier" => source
            .get(init.byte_range())
            .map(clean_ident)
            .and_then(|name| scope.get(name))
            .and_then(|entry| {
                if matches!(&entry.binding, Binding::Declared) {
                    None
                } else {
                    entry.static_type.clone()
                }
            }),
        _ => None,
    }
}

fn declarator_initializer<'a>(declarator: Node<'a>, name_node: Node<'a>) -> Option<Node<'a>> {
    let mut cursor = declarator.walk();
    let child = declarator
        .named_children(&mut cursor)
        .find(|child| *child != name_node)?;
    if child.kind() == "equals_value_clause" {
        child.named_child(0)
    } else {
        Some(child)
    }
}
