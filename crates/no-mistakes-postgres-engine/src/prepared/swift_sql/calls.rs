use super::exprs::{call_callee, call_suffix, closure_binding_for_call, executed_call};
use super::scope::lambda_param_names;
use super::types::{Binding, ImportScope, Scope};
use super::walk::Collector;
use tree_sitter::Node;

impl Collector<'_> {
    pub(super) fn walk_call(&mut self, node: Node<'_>, imports: &ImportScope, scope: &mut Scope) {
        if let Some(call) = executed_call(node, self.state.source, imports, scope) {
            self.state.calls.push(call);
        }
        let closure_binding = closure_binding_for_call(node, self.state.source, imports, scope);
        if let Some(callee) = call_callee(node) {
            self.walk_node(callee, imports, scope);
            // Without a resolved method signature a string receiver may mutate.
            if let Some((receiver, _)) = super::exprs::split_navigation(callee, self.state.source) {
                if let Some(name) =
                    super::scope::extract_assignable_ident(receiver, self.state.source)
                {
                    if scope
                        .get(name)
                        .is_some_and(|e| matches!(e.binding, Binding::Sql(_)))
                    {
                        scope.remove(name);
                    }
                }
            }
        }
        let Some(suffix) = call_suffix(node) else {
            return;
        };
        let mut cursor = suffix.walk();
        for child in suffix.named_children(&mut cursor) {
            match child.kind() {
                "lambda_literal" => {
                    self.walk_lambda(child, closure_binding.clone(), imports, scope);
                }
                "value_arguments" => {
                    let mut arg_cursor = child.walk();
                    for arg in child.named_children(&mut arg_cursor) {
                        if let Some(lambda) = arg
                            .named_children(&mut arg.walk())
                            .find(|item| item.kind() == "lambda_literal")
                        {
                            self.walk_lambda(lambda, closure_binding.clone(), imports, scope);
                        } else {
                            self.walk_node(arg, imports, scope);
                        }
                    }
                }
                _ => self.walk_node(child, imports, scope),
            }
        }
    }

    pub(super) fn walk_lambda(
        &mut self,
        node: Node<'_>,
        proven_param: Option<Binding>,
        imports: &ImportScope,
        scope: &mut Scope,
    ) {
        let mut lambda_scope = scope.clone();
        lambda_scope.remove("$0");
        let params = lambda_param_names(node, self.state.source);
        for param in &params {
            lambda_scope.remove(*param);
        }
        if let Some(binding) = proven_param {
            let target = match params.first().copied() {
                Some("_") => None,
                Some(first) => Some(first),
                None => Some("$0"),
            };
            self.set_binding(target, Some(binding), None, &mut lambda_scope);
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() != "lambda_function_type" {
                self.walk_node(child, imports, &mut lambda_scope);
            }
        }
    }
}
