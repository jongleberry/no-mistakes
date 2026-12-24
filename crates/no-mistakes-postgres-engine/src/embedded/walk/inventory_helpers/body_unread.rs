//! Uses of a tracked executor that leave a helper with no SQL to read.
//!
//! Only `postgres-lock-reason` reads these, to keep the advisory at the caller.

use super::body::{BodyWalker, ScopeBinding};
use super::model::{ExecutorOrigin, InventoryEffect};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind};

impl<'a> BodyWalker<'a, '_> {
    /// A method call without arguments, such as `tx.client()`: what it gives
    /// back can run any SQL.
    pub(super) fn record_method_use(&mut self, call: &CallExpression<'a>, origin: ExecutorOrigin) {
        let span = (call.span.start, call.span.end);
        if !self.ctx.unused_results.contains(&span) {
            self.helper.effects.push(InventoryEffect::UnreadUse {
                origin,
                call_span: span,
                value: false,
            });
        }
    }

    /// The executor itself handed back to the caller of the helper.
    pub(super) fn record_returned(&mut self, expr: &Expression<'a>) {
        match unwrap_ts_wrappers(expr) {
            Expression::AwaitExpression(awaited) => self.record_returned(&awaited.argument),
            Expression::ConditionalExpression(choice) => {
                self.record_returned(&choice.consequent);
                self.record_returned(&choice.alternate);
            }
            Expression::LogicalExpression(logical) => {
                self.record_returned(&logical.left);
                self.record_returned(&logical.right);
            }
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    match property {
                        ObjectPropertyKind::ObjectProperty(p) => self.record_returned(&p.value),
                        ObjectPropertyKind::SpreadProperty(p) => self.record_returned(&p.argument),
                        ObjectPropertyKind::MethodProperty(_) => {}
                    }
                }
            }
            value => {
                let span = oxc_span::GetSpan::span(value);
                let origins = match value {
                    Expression::Identifier(id) => match self.lookup_binding(id.name.as_str()) {
                        Some(ScopeBinding::Options(fields)) => fields
                            .iter()
                            .map(|(_, binding)| binding.origin.clone())
                            .collect(),
                        _ => self.tracked_origins(value),
                    },
                    _ => self.tracked_origins(value),
                };
                for origin in origins {
                    self.helper.effects.push(InventoryEffect::UnreadUse {
                        origin,
                        call_span: (span.start, span.end),
                        value: true,
                    });
                }
            }
        }
    }

    pub(super) fn tracked_origins(&self, expr: &Expression<'a>) -> Vec<ExecutorOrigin> {
        super::body_alias::resolve_tracked_expr(self, expr)
            .map(|binding| binding.origin)
            .into_iter()
            .collect()
    }
}
