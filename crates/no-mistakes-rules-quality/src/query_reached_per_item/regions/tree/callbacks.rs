use super::{children, syntax, Context, Node, Walker};

impl Walker<'_> {
    pub(super) fn walk_iterator(&mut self, node: Node<'_>, callee: &str, context: Context) {
        let nested = children(node).find(|child| child.kind() == "call_suffix");
        let host = nested.unwrap_or(node);
        let trailing = children(host).find(|child| {
            syntax::iterator_body(node, *child)
                || matches!(child.kind(), "annotated_lambda" | "lambda_literal")
        });
        let arguments = children(host).find(|child| {
            matches!(
                child.kind(),
                "argument_list" | "arguments" | "value_arguments"
            )
        });
        let callback = trailing.or_else(|| {
            let args: Vec<_> = arguments
                .into_iter()
                .flat_map(children)
                .filter(|argument| !argument.is_extra())
                .collect();
            args.iter()
                .find(|argument| argument.kind() == "block_argument")
                .copied()
                .or_else(|| args.get(callback_index(callee, args.len())).copied())
        });
        if let Some(suffix) = nested {
            for child in children(node).filter(|child| *child != suffix) {
                self.walk(child, context);
            }
        }
        for child in children(host) {
            if Some(child) == callback {
                if syntax::iterator_body(node, child) {
                    let scope = self.with_bindings(
                        child,
                        Context {
                            repeated: Some("each"),
                            ..context
                        },
                    );
                    self.walk(child, scope);
                } else {
                    self.walk_callback(child, callee, context);
                }
            } else if Some(child) == arguments {
                for argument in children(child) {
                    if Some(argument) == callback {
                        self.walk_callback(argument, callee, context);
                    } else {
                        self.walk(argument, context);
                    }
                }
            } else {
                self.walk(child, context);
            }
        }
    }

    pub(super) fn report_unknown_callbacks(&mut self, node: Node<'_>, context: Context) {
        let host = children(node)
            .find(|child| child.kind() == "call_suffix")
            .unwrap_or(node);
        let callback = children(host).find(|child| {
            syntax::iterator_body(node, *child)
                || (matches!(child.kind(), "annotated_lambda" | "lambda_literal")
                    && self.is_function_value(callback_value(*child)))
                || (matches!(
                    child.kind(),
                    "argument_list" | "arguments" | "value_arguments"
                ) && children(*child).any(|arg| self.is_function_value(callback_value(arg))))
        });
        if let Some(callback) = callback {
            self.record(
                callback,
                "<callback>",
                Context {
                    repeated: Some("each"),
                    ..context
                },
            );
        }
    }

    fn is_function_value(&self, node: Node<'_>) -> bool {
        syntax::closure(node)
            || matches!(node.kind(), "method_reference" | "block_argument")
            || super::calls::chain(node, self.source).is_some_and(|name| {
                if self.extension == "go" && node.kind() == "identifier" {
                    self.go_function_value(node)
                } else {
                    self.function_values.contains(name.as_str())
                }
            })
    }

    fn go_function_value(&self, mut node: Node<'_>) -> bool {
        // Resolve aliases at their initializer, before the new binding enters scope.
        let mut name = super::text(node, self.source);
        while let Some(value) = super::scopes::go_local(node, self.source, name) {
            if value.kind() != "identifier" {
                return matches!(value.kind(), "func_literal" | "function_type");
            }
            node = value;
            name = super::text(value, self.source);
        }
        self.function_values.contains(name)
    }

    fn walk_callback(&mut self, node: Node<'_>, callee: &str, context: Context) {
        let target = callback_value(node);
        if syntax::closure(target) {
            self.walk(
                target,
                Context {
                    iterator_argument: true,
                    ..context
                },
            );
        } else {
            if !query_builder(callee) || self.is_function_value(target) {
                self.record(
                    target,
                    "<callback>",
                    Context {
                        repeated: Some("each"),
                        ..context
                    },
                );
            }
            self.walk(node, context);
        }
    }
}

fn callback_value(node: Node<'_>) -> Node<'_> {
    match node.kind() {
        "argument" | "value_argument" | "annotated_lambda" => children(node)
            .filter(|child| !child.is_extra())
            .last()
            .map_or(node, callback_value),
        _ => node,
    }
}

fn query_builder(callee: &str) -> bool {
    let method = super::super::split_separator(callee).map_or(callee, |(_, name)| name);
    matches!(method, "where" | "select")
}

fn callback_index(callee: &str, arity: usize) -> usize {
    let (receiver, method) = super::super::split_separator(callee).unwrap_or(("", callee));
    match method {
        "ForEach" if arity > 1 && receiver.rsplit('.').next() == Some("Array") => 1,
        "array_filter" | "array_reduce" | "array_walk" => 1,
        "fold" | "reduce" | "Aggregate" if arity > 1 => 1,
        _ => 0,
    }
}

// Go pairs names and initializers by position in a multi-value declaration.
pub(super) fn go_initializer<'a>(node: Node<'a>, field: &str, index: usize) -> Node<'a> {
    let Some(list) = node.child_by_field_name(field) else {
        return node;
    };
    let Some(mut expr) = children(list).filter(|item| !item.is_extra()).nth(index) else {
        return node;
    };
    while expr.kind() == "parenthesized_expression" {
        let Some(inner) = children(expr).find(|item| !item.is_extra()) else {
            return node;
        };
        expr = inner;
    }
    expr
}
