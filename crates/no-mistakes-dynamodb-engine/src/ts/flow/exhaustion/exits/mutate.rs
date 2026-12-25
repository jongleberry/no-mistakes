//! Calls that put leftovers into a collection.
use super::flow::{root, Flow};
use crate::carriers::Carry;
use crate::ts::literals::unwrap_ast;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_ast_visit::Visit;

impl Flow {
    // `push` and friends put their arguments into the receiver.
    pub(super) fn mutate(&mut self, c: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(m) = unwrap_ast(&c.callee) else {
            return;
        };
        let value = |flow: &Self, args: &[Argument<'_>]| {
            args.iter()
                .filter_map(|a| match a {
                    Argument::SpreadElement(s) => Some(flow.value(&s.argument)),
                    a => a.as_expression().map(|e| flow.value(e)),
                })
                .max()
                .unwrap_or(Carry::No)
        };
        match m.property.name.as_str() {
            "push" | "unshift" | "splice" | "set" | "add" => {
                if let Some(root) = root(&m.object) {
                    let value = value(self, &c.arguments);
                    self.carriers.add(root, value);
                }
            }
            "assign" if root(&m.object) == Some("Object") => {
                let Some((to, from)) = c.arguments.split_first() else {
                    return;
                };
                if let Some(to) = to.as_expression().and_then(root) {
                    let value = value(self, from);
                    self.carriers.add(to, value);
                }
            }
            "forEach" => {
                let item = self.value(&m.object);
                for arg in &c.arguments {
                    let Some(Expression::ArrowFunctionExpression(f)) = arg.as_expression() else {
                        continue;
                    };
                    for param in &f.params.items {
                        for id in param.pattern.get_binding_identifiers() {
                            self.carriers.add(&id.name, item);
                        }
                    }
                    self.conditionally(|flow| flow.visit_arrow_function_body(&f.body));
                }
            }
            _ => {}
        }
    }
}
