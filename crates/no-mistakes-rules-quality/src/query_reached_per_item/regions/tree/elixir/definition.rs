use super::super::scopes;
use super::{child_kind, children, text, Context, Node, Walker};

impl Walker<'_> {
    pub(super) fn walk_elixir_definition(
        &mut self,
        mut signature: Node<'_>,
        body: Option<Node<'_>>,
        arguments: Option<Node<'_>>,
        context: Context,
    ) {
        if signature.kind() == "binary_operator" {
            signature = signature.child_by_field_name("left").unwrap_or(signature);
        }
        let name = signature.child_by_field_name("target").unwrap_or(signature);
        let mut parameters = Vec::new();
        let mut defaults = Vec::new();
        for parameter in child_kind(signature, "arguments")
            .into_iter()
            .flat_map(children)
        {
            let binding = if parameter.kind() == "binary_operator"
                && parameter
                    .child_by_field_name("operator")
                    .is_some_and(|op| op.kind() == r"\\")
            {
                defaults.extend(parameter.child_by_field_name("right"));
                parameter.child_by_field_name("left").unwrap_or(parameter)
            } else {
                parameter
            };
            collect_bindings(binding, &mut parameters);
        }
        let inner = self.enter_function(
            scopes::definition_name(signature, text(name, self.source)),
            parameters,
            context,
        );
        let inner = self.with_bindings(signature, inner);
        for default in defaults {
            self.walk(default, inner);
        }
        for body in body.into_iter().chain(
            arguments
                .into_iter()
                .flat_map(children)
                .filter(|node| node.kind() == "keywords"),
        ) {
            let scope = self.with_bindings(body, inner);
            self.walk(body, scope);
        }
    }
}

fn collect_bindings<'tree>(node: Node<'tree>, parameters: &mut Vec<Node<'tree>>) {
    if node.kind() == "identifier" {
        parameters.push(node);
    } else {
        for child in children(node) {
            collect_bindings(child, parameters);
        }
    }
}
