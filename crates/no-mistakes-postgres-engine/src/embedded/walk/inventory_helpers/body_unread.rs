//! Uses of a tracked executor that leave a helper with no SQL to read.
//!
//! Only `postgres-lock-reason` reads these, to keep the advisory at the caller.

use super::body::{BodyWalker, ScopeBinding};
use super::model::{ExecutorOrigin, InventoryEffect};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpressionElement, CallExpression, Expression, ObjectPropertyKind};
use oxc_span::{GetSpan, Span};

impl<'a> BodyWalker<'a, '_> {
    pub(super) fn mark_built_unresolved(
        &mut self,
        built: &super::library_built::Built,
        span: Span,
    ) {
        for origin in built
            .fields
            .iter()
            .map(|(_, b)| b.origin.clone())
            .chain(built.spreads.iter().map(|(b, _)| b.origin.clone()))
        {
            self.mark_unresolved(origin, span);
        }
    }

    /// A method call without arguments, such as `tx.client()`: what it gives
    /// back can run any SQL.
    pub(super) fn record_method_use(&mut self, call: &CallExpression<'a>, origin: ExecutorOrigin) {
        let span = (call.span.start, call.span.end);
        if !self.ctx.unused_results.contains(&span) {
            self.helper.effects.push(InventoryEffect::UnreadUse {
                origin,
                call_span: span,
                value: false,
                imports: Vec::new(),
            });
        }
    }

    /// The executor itself handed back to the caller of the helper.
    pub(super) fn record_returned(&mut self, expr: &Expression<'a>) {
        for (origin, span) in self.executor_values(expr) {
            self.helper.effects.push(InventoryEffect::UnreadUse {
                origin,
                call_span: (span.start, span.end),
                value: true,
                imports: Vec::new(),
            });
        }
    }

    /// Each executor a value holds, with the span of the part that holds it.
    pub(super) fn executor_values(&self, expr: &Expression<'a>) -> Vec<(ExecutorOrigin, Span)> {
        let mut out = Vec::new();
        self.collect_executors(expr, &mut out);
        out
    }

    fn collect_executors(&self, expr: &Expression<'a>, out: &mut Vec<(ExecutorOrigin, Span)>) {
        match unwrap_ts_wrappers(expr) {
            Expression::AwaitExpression(awaited) => self.collect_executors(&awaited.argument, out),
            Expression::ConditionalExpression(choice) => {
                self.collect_executors(&choice.consequent, out);
                self.collect_executors(&choice.alternate, out);
            }
            Expression::LogicalExpression(logical) => {
                self.collect_executors(&logical.left, out);
                self.collect_executors(&logical.right, out);
            }
            Expression::ArrayExpression(array) => {
                for element in &array.elements {
                    if let ArrayExpressionElement::SpreadElement(spread) = element {
                        self.collect_executors(&spread.argument, out);
                    } else if let Some(value) = element.as_expression() {
                        self.collect_executors(value, out);
                    }
                }
            }
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    match property {
                        ObjectPropertyKind::ObjectProperty(p) => {
                            self.collect_executors(&p.value, out);
                        }
                        ObjectPropertyKind::SpreadProperty(p) => {
                            self.collect_executors(&p.argument, out);
                        }
                        ObjectPropertyKind::MethodProperty(_) => {}
                    }
                }
            }
            value => {
                let origins = match value {
                    Expression::Identifier(id) => match self.lookup_binding(id.name.as_str()) {
                        Some(ScopeBinding::Options(built)) => built
                            .fields
                            .iter()
                            .map(|(_, binding)| binding.origin.clone())
                            .chain(
                                built
                                    .spreads
                                    .iter()
                                    .map(|(binding, _)| binding.origin.clone()),
                            )
                            .collect(),
                        _ => self.tracked_origins(value),
                    },
                    Expression::StaticMemberExpression(member) => {
                        let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
                            out.extend(
                                self.tracked_origins(value)
                                    .into_iter()
                                    .map(|origin| (origin, value.span())),
                            );
                            return;
                        };
                        match self.lookup_binding(id.name.as_str()) {
                            Some(ScopeBinding::Options(built)) => {
                                let key = member.property.name.as_str();
                                if let Some((_, binding)) =
                                    built.fields.iter().find(|(k, _)| k == key)
                                {
                                    vec![binding.origin.clone()]
                                } else {
                                    built
                                        .spreads
                                        .iter()
                                        .filter(|(_, excluded)| !excluded.iter().any(|k| k == key))
                                        .map(|(binding, _)| binding.origin.clone())
                                        .collect()
                                }
                            }
                            _ => self.tracked_origins(value),
                        }
                    }
                    _ => self.tracked_origins(value),
                };
                out.extend(origins.into_iter().map(|origin| (origin, value.span())));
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
