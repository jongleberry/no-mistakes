use super::{children, scopes, syntax, text, Context, Node, Walker};

impl Walker<'_> {
    pub(super) fn enter_function(
        &mut self,
        name: String,
        parameters: Vec<Node<'_>>,
        outer: Context,
    ) -> Context {
        let mut shadows = parameters
            .into_iter()
            .map(|parameter| {
                text(parameter, self.source)
                    .trim_start_matches('$')
                    .to_owned()
            })
            .collect::<Vec<_>>();
        if let Some(outer) = outer.function {
            shadows.extend(self.scan.shadows[outer].1.iter().cloned());
        }
        let function = self.scan.functions.len();
        self.scan.functions.push(name.clone());
        self.scan.shadows.push((name, shadows));
        Context {
            function: Some(function),
            binding_scope: outer.binding_scope,
            ..Context::default()
        }
    }

    pub(super) fn closure_context(&mut self, node: Node<'_>, context: Context) -> Context {
        if context.iterator_argument {
            self.with_bindings(
                node,
                Context {
                    repeated: Some("each"),
                    iterator_argument: false,
                    ..context
                },
            )
        } else {
            self.enter_closure(node, context)
        }
    }

    pub(super) fn enter_closure(&mut self, node: Node<'_>, outer: Context) -> Context {
        let point = node.start_position();
        let name = format!("<closure:{}:{}>", point.row + 1, point.column + 1);
        let scope = self.enter_function(name, syntax::parameters(node), outer);
        self.with_bindings(node, scope)
    }

    pub(super) fn with_bindings(&mut self, node: Node<'_>, mut context: Context) -> Context {
        let mut nodes = Vec::new();
        for child in children(node) {
            scopes::possible_bindings(child, &mut nodes, context.binding_scope.is_some());
        }
        let mut names = context
            .binding_scope
            .map_or_else(Default::default, |index| {
                self.possible_bindings[index].clone()
            });
        names.extend(
            nodes
                .into_iter()
                // Using the package name in a selector does not bind it.
                .filter(|node| {
                    self.extension != "go"
                        || !node.parent().is_some_and(|parent| {
                            parent.kind() == "selector_expression"
                                && parent.child_by_field_name("operand") == Some(*node)
                        })
                })
                .map(|node| text(node, self.source).trim_start_matches('$')),
        );
        context.binding_scope = Some(self.possible_bindings.len());
        self.possible_bindings.push(names);
        context
    }

    pub(super) fn could_shadow(&self, callee: &str, context: Context) -> bool {
        context
            .binding_scope
            .is_some_and(|index| self.possible_bindings[index].contains(callee))
    }
}
