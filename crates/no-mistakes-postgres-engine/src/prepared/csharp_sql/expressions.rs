use super::commands::apply_command_property;
use super::exprs::{executed_call, resolve_binding};
use super::scope::remove_lambda_params;
use super::types::{clean_ident, Binding, Scope, UsingScope};
use super::walk::Collector;
use tree_sitter::Node;

impl Collector<'_> {
    pub(super) fn walk_var_decl(&mut self, node: Node<'_>, usings: &UsingScope, scope: &mut Scope) {
        let declared_type = node
            .child_by_field_name("type")
            .and_then(|ty| self.state.source.get(ty.byte_range()))
            .and_then(|raw| usings.resolve_type(raw));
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
                resolve_binding(expr, declared_type, self.state.source, usings, scope)
            });
            scope.remove(name);
            if let Some(binding) = binding {
                let stamp = self.next_stamp();
                scope.insert(name.to_owned(), (binding, stamp));
            }
        }
    }

    pub(super) fn walk_expr(&mut self, node: Node<'_>, usings: &UsingScope, scope: &mut Scope) {
        match node.kind() {
            "conditional_expression" | "switch_expression" => {
                self.walk_choice(node, &mut usings.clone(), scope);
            }
            "invocation_expression" => {
                if let Some(call) = executed_call(node, self.state.source, usings, scope) {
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
                for (binding, _) in lambda_scope.values_mut() {
                    if let Binding::Command(command) = binding {
                        command.sql.clear();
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

    fn apply_assignment(
        &mut self,
        left: Node<'_>,
        right: Node<'_>,
        simple: bool,
        usings: &UsingScope,
        scope: &mut Scope,
    ) {
        match left.kind() {
            "identifier" => {
                let name =
                    clean_ident(self.state.source.get(left.byte_range()).unwrap_or_default());
                let binding = if simple {
                    resolve_binding(right, None, self.state.source, usings, scope)
                } else {
                    None
                };
                scope.remove(name);
                if let Some(binding) = binding {
                    let stamp = self.next_stamp();
                    scope.insert(name.to_owned(), (binding, stamp));
                }
            }
            "member_access_expression" => {
                let Some(recv) = left.child_by_field_name("expression") else {
                    return;
                };
                let Some(member) = left.child_by_field_name("name") else {
                    return;
                };
                if recv.kind() != "identifier" {
                    return;
                }
                let recv_name =
                    clean_ident(self.state.source.get(recv.byte_range()).unwrap_or_default());
                let prop = clean_ident(
                    self.state
                        .source
                        .get(member.byte_range())
                        .unwrap_or_default(),
                );
                let Some((Binding::Command(mut state), _)) = scope.get(recv_name).cloned() else {
                    return;
                };
                if simple {
                    apply_command_property(
                        &mut state,
                        prop,
                        right,
                        self.state.source,
                        usings,
                        scope,
                    );
                } else if prop == "CommandText" {
                    state.sql.clear();
                }
                let stamp = self.next_stamp();
                // Update aliases together while keeping branch snapshots independent.
                for (binding, version) in scope.values_mut() {
                    if let Binding::Command(other) = binding {
                        if other.creation == state.creation {
                            other.clone_from(&state);
                            *version = stamp;
                        }
                    }
                }
            }
            _ => {}
        }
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
