use super::{calls::chain, children, syntax::child_kind, text, Context, Walker};
use tree_sitter::Node;

impl Walker<'_> {
    pub(super) fn walk_elixir(&mut self, node: Node<'_>, context: Context) -> bool {
        if let Some(operand) = capture_operand(node) {
            let scope = self.closure_context(node, context);
            if operand.kind() == "binary_operator"
                && operand
                    .child_by_field_name("operator")
                    .is_some_and(|op| op.kind() == "/")
                && operand
                    .child_by_field_name("right")
                    .is_some_and(|arity| arity.kind() == "integer")
            {
                if let Some(callee) = operand
                    .child_by_field_name("left")
                    .and_then(|target| chain(target, self.source))
                {
                    self.record(operand, &callee, scope);
                    return true;
                }
            }
            self.walk(operand, scope);
            return true;
        }
        if node.kind() == "anonymous_function" {
            let scope = self.closure_context(node, context);
            for child in children(node) {
                self.walk(child, scope);
            }
            return true;
        }
        if node.kind() != "call" {
            return false;
        }
        let Some(target) = node.child_by_field_name("target") else {
            return false;
        };
        let name = text(target, self.source);
        let arguments = child_kind(node, "arguments");
        let body = child_kind(node, "do_block");

        match name {
            "def" | "defp" | "defmacro" | "defmacrop" => {
                if let Some(signature) = arguments.and_then(|args| args.named_child(0)) {
                    self.walk_elixir_definition(signature, body, arguments, context);
                }
            }
            "defmodule" => {
                if let Some(body) = body {
                    self.walk(body, Context::default());
                }
            }
            "for" => {
                let repeated = Context {
                    repeated: Some("for"),
                    ..context
                };
                for (index, argument) in arguments.into_iter().flat_map(children).enumerate() {
                    if argument.kind() == "keywords" {
                        for pair in children(argument) {
                            let per_item = pair
                                .child_by_field_name("key")
                                .is_some_and(|key| text(key, self.source).trim_end() == "do:");
                            self.walk(pair, if per_item { repeated } else { context });
                        }
                    } else {
                        self.walk(argument, if index == 0 { context } else { repeated });
                    }
                }
                if let Some(body) = body {
                    self.walk(body, repeated);
                }
            }
            _ => {
                let receiver_chain = node.parent().is_some_and(|parent| {
                    parent.kind() == "dot" && parent.child_by_field_name("left") == Some(node)
                });
                let callee = ((arguments.is_some() || !receiver_chain)
                    && !matches!(
                        name,
                        "if" | "unless" | "case" | "cond" | "with" | "try" | "receive"
                    ))
                .then(|| chain(target, self.source).unwrap_or_else(|| "<expr>".to_owned()));
                if let Some(callee) = &callee {
                    self.record(node, callee, context);
                }
                let callback = callee
                    .as_deref()
                    .filter(|callee| super::super::iterators::elixir(callee))
                    .and_then(|_| {
                        arguments
                            .into_iter()
                            .flat_map(children)
                            .filter(|argument| !argument.is_extra())
                            .last()
                    });
                for argument in arguments.into_iter().flat_map(children) {
                    if callback.is_none()
                        && (argument.kind() == "anonymous_function"
                            || capture_operand(argument).is_some())
                    {
                        self.record(
                            argument,
                            "<callback>",
                            Context {
                                repeated: Some("each"),
                                ..context
                            },
                        );
                    }
                    let selected = callback == Some(argument);
                    let readable = argument.kind() == "anonymous_function"
                        || capture_operand(argument).is_some();
                    if selected && !readable {
                        self.record(
                            argument,
                            "<callback>",
                            Context {
                                repeated: Some("each"),
                                ..context
                            },
                        );
                    }
                    self.walk(
                        argument,
                        Context {
                            iterator_argument: selected && readable,
                            ..context
                        },
                    );
                }
                self.walk(target, context);
                if let Some(body) = body {
                    self.walk(body, context);
                }
            }
        }
        true
    }

    fn walk_elixir_definition(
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
        for parameter in child_kind(signature, "arguments")
            .into_iter()
            .flat_map(children)
        {
            collect_bindings(parameter, &mut parameters);
        }
        let inner = self.enter_function(
            super::scopes::definition_name(signature, text(name, self.source)),
            parameters,
            context,
        );
        for body in body.into_iter().chain(
            arguments
                .into_iter()
                .flat_map(children)
                .filter(|node| node.kind() == "keywords"),
        ) {
            self.walk(body, inner);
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

fn capture_operand(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind() != "unary_operator" || node.child_by_field_name("operator")?.kind() != "&" {
        return None;
    }
    node.child_by_field_name("operand")
        .filter(|operand| operand.kind() != "integer")
}
