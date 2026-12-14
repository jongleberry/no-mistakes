use super::control_flow;
use super::expr::{populate_command_input, populate_from_static_expr};
use super::imports::{map_client_method, map_paginator_symbol};
use super::literals::line_for_offset;
use super::visit::TsCollector;
use crate::facts::{DynamoLanguage, DynamoOpKind, DynamoOperationFact};
use oxc_ast::ast::{CallExpression, Expression};
use oxc_ast_visit::walk;
use oxc_span::Span;

impl<'a> TsCollector<'a> {
    pub(super) fn span_str(&self, span: Span) -> &'a str {
        self.source
            .get(span.start as usize..span.end as usize)
            .unwrap_or_default()
    }

    pub(super) fn finish_fact(&mut self, mut fact: DynamoOperationFact) {
        fact.in_loop = self.loop_depth > 0;
        let block = self
            .scope_stack
            .last()
            .map_or(self.source, |s| self.span_str(*s));
        let hdr = self.loop_header.map(|s| self.span_str(s));
        control_flow::apply_block_context(&mut fact, block, hdr, self.for_await_paginator);
        if let Some(fn_name) = &self.current_fn {
            self.wrapper_ops
                .entry(fn_name.clone())
                .or_insert(fact.operation);
        }
        self.operations.push(fact);
    }

    pub(super) fn record_op(
        &mut self,
        span: Span,
        op: DynamoOpKind,
        input: Option<&Expression<'_>>,
        via: Option<String>,
    ) {
        let line = line_for_offset(self.source, span.start as usize);
        let mut fact = DynamoOperationFact::new(
            DynamoLanguage::TypeScript,
            self.rel_path.to_owned(),
            line,
            op,
        );
        fact.via_wrapper = via;
        if let Some(expr) = input {
            populate_command_input(expr, self.source, &self.consts, &mut fact);
        }
        self.finish_fact(fact);
    }

    pub(super) fn match_command_new<'b>(
        &self,
        expr: &'b Expression<'b>,
    ) -> Option<(DynamoOpKind, Option<&'b Expression<'b>>)> {
        let Expression::NewExpression(new_expr) = expr else {
            return None;
        };
        let op = match &new_expr.callee {
            Expression::Identifier(id) => self.imports.resolve_command_name(id.name.as_str())?,
            Expression::StaticMemberExpression(m) => {
                let Expression::Identifier(ns) = &m.object else {
                    return None;
                };
                self.imports
                    .namespaces
                    .contains(ns.name.as_str())
                    .then(|| self.imports.resolve_command_name(m.property.name.as_str()))??
            }
            _ => return None,
        };
        Some((
            op,
            new_expr.arguments.first().and_then(|a| a.as_expression()),
        ))
    }

    pub(super) fn match_paginator_call(&self, call: &CallExpression<'_>) -> Option<DynamoOpKind> {
        match &call.callee {
            Expression::Identifier(id) => self.imports.resolve_paginator_name(id.name.as_str()),
            Expression::StaticMemberExpression(m) => {
                let Expression::Identifier(ns) = &m.object else {
                    return None;
                };
                self.imports
                    .namespaces
                    .contains(ns.name.as_str())
                    .then(|| map_paginator_symbol(m.property.name.as_str()))?
            }
            _ => None,
        }
    }

    pub(super) fn handle_call(&mut self, call: &CallExpression<'a>) -> bool {
        if let Expression::StaticMemberExpression(member) = &call.callee {
            let prop = member.property.name.as_str();
            if prop == "send" {
                if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression()) {
                    if let Some((op, input)) = self.match_command_new(arg) {
                        self.record_op(call.span, op, input, None);
                        return true;
                    }
                    if let Expression::Identifier(id) = arg {
                        if let Some((op, captured)) =
                            self.command_vars.get(id.name.as_str()).cloned()
                        {
                            let line = line_for_offset(self.source, call.span.start as usize);
                            let mut fact = DynamoOperationFact::new(
                                DynamoLanguage::TypeScript,
                                self.rel_path.to_owned(),
                                line,
                                op,
                            );
                            if let Some(expr) = captured {
                                populate_from_static_expr(expr, &mut fact);
                            }
                            self.finish_fact(fact);
                            return true;
                        }
                    }
                }
            } else if matches!(prop, "map" | "forEach") {
                self.loop_depth += 1;
                walk::walk_call_expression(self, call);
                self.loop_depth -= 1;
                return true;
            } else if let Expression::Identifier(obj) = &member.object {
                if self.imports.client_vars.contains(obj.name.as_str()) {
                    if let Some(op) = map_client_method(prop) {
                        self.record_op(
                            call.span,
                            op,
                            call.arguments.first().and_then(|a| a.as_expression()),
                            None,
                        );
                        return true;
                    }
                }
            }
        } else if let Expression::Identifier(id) = &call.callee {
            let name = id.name.as_str();
            let arg0 = call.arguments.first().and_then(|a| a.as_expression());
            if let Some(&op) = self.wrapper_ops.get(name) {
                self.record_op(call.span, op, arg0, Some(name.to_owned()));
                return true;
            }
            if self.imports.custom_wrappers.contains(name) {
                self.record_op(
                    call.span,
                    DynamoOpKind::Unknown,
                    arg0,
                    Some(name.to_owned()),
                );
                return true;
            }
        }
        if let Some(op) = self.match_paginator_call(call) {
            self.record_op(
                call.span,
                op,
                call.arguments.get(1).and_then(|a| a.as_expression()),
                None,
            );
            return true;
        }
        false
    }
}
