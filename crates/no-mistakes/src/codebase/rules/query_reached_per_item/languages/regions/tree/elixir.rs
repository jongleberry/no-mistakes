use super::{calls::chain, children, syntax::child_kind, text, Context, Walker};
use tree_sitter::Node;

mod definition;

impl Walker<'_> {
    pub(super) fn walk_elixir(&mut self, node: Node<'_>, context: Context) -> bool {
        if let Some(operand) = capture_operand(node) {
            let scope = self.closure_context(node, context);
            let named_function = operand.kind() == "binary_operator"
                && operand
                    .child_by_field_name("operator")
                    .is_some_and(|op| op.kind() == "/")
                && operand
                    .child_by_field_name("right")
                    .is_some_and(|arity| arity.kind() == "integer");
            let callee = named_function
                .then(|| operand.child_by_field_name("left"))
                .flatten()
                .and_then(|target| chain(target, self.source));
            match callee {
                Some(callee) => self.record(operand, &callee, scope),
                None => self.walk(operand, scope),
            }
            return true;
        }
        if node.kind() == "anonymous_function" {
            let scope = self.closure_context(node, context);
            for child in children(node) {
                self.walk(child, scope);
            }
            return true;
        }
        let Some(target) = node
            .child_by_field_name("target")
            .filter(|_| node.kind() == "call")
        else {
            return false;
        };
        let name = text(target, self.source);
        let arguments = child_kind(node, "arguments");
        let body = child_kind(node, "do_block");

        match name {
            "defmacro" | "defmacrop" => {}
            "def" | "defp" => {
                for signature in arguments.and_then(|args| args.named_child(0)).into_iter() {
                    self.walk_elixir_definition(signature, body, arguments, context);
                }
            }
            "defmodule" => {
                for body in body.into_iter() {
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
                self.walk_elixir_arguments(node, target, name, arguments, context);
                self.walk(target, context);
                if let Some(body) = body {
                    self.walk(body, context);
                }
            }
        }
        true
    }
    fn walk_elixir_arguments(
        &mut self,
        node: Node<'_>,
        target: Node<'_>,
        name: &str,
        arguments: Option<Node<'_>>,
        context: Context,
    ) {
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
        let explicit_arguments = || {
            arguments
                .into_iter()
                .flat_map(children)
                .filter(|argument| !argument.is_extra())
        };
        let piped = usize::from(is_pipe_target(node));
        let callback = callee.as_deref().and_then(|callee| {
            let arity = explicit_arguments().count() + piped;
            let slot = super::super::iterators::elixir_callback(callee, arity)?;
            slot.checked_sub(piped)
                .and_then(|slot| explicit_arguments().nth(slot))
        });
        for argument in explicit_arguments() {
            let selected = callback == Some(argument);
            let readable =
                argument.kind() == "anonymous_function" || capture_operand(argument).is_some();
            if (callback.is_none() && readable) || (selected && !readable) {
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
    }
}

fn is_pipe_target(node: Node<'_>) -> bool {
    node.parent().is_some_and(|parent| {
        parent.kind() == "binary_operator"
            && parent.child_by_field_name("right") == Some(node)
            && parent
                .child_by_field_name("operator")
                .is_some_and(|operator| operator.kind() == "|>")
    })
}

fn capture_operand(node: Node<'_>) -> Option<Node<'_>> {
    node.child_by_field_name("operator")
        .filter(|operator| node.kind() == "unary_operator" && operator.kind() == "&")
        .and_then(|_| node.child_by_field_name("operand"))
        .filter(|operand| operand.kind() != "integer")
}
