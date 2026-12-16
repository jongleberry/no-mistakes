use super::control_flow;
use super::expr::{populate_command_input, populate_from_static_expr};
use super::imports::map_client_method;
use super::literals::{line_for_offset, unwrap_ast, StaticExpr};
use super::member_callee_path;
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

    pub(super) fn finish_fact(&mut self, mut fact: DynamoOperationFact, span: Span) {
        fact.in_loop = self.loop_depth > 0;
        let scope = self.scope_stack.last().copied();
        let block = scope.map_or(self.source, |s| self.span_str(s));
        if self.for_await_paginator
            || !matches!(
                fact.operation,
                DynamoOpKind::PaginateQuery | DynamoOpKind::PaginateScan
            )
        {
            self.flow.classify(
                &mut fact,
                span.start as usize,
                scope.map(|s| s.start as usize),
                self.direct_return_call_start == Some(span.start),
                false,
            );
        }
        fact.post_read_filter |= fact.operation.is_read() && control_flow::post_filter(block);
        if let Some(fn_name) = &self.current_fn {
            self.wrapper_ops
                .entry(fn_name.clone())
                .or_insert(fact.operation);
        }
        self.operations.record(span, fact);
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
        self.finish_fact(fact, span);
    }

    pub(super) fn record_captured_op(
        &mut self,
        span: Span,
        op: DynamoOpKind,
        input: Option<StaticExpr>,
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
            populate_from_static_expr(expr, &mut fact);
        }
        self.finish_fact(fact, span);
    }

    pub(super) fn match_command_new<'b>(
        &self,
        expr: &'b Expression<'b>,
    ) -> Option<(DynamoOpKind, Option<&'b Expression<'b>>)> {
        let Expression::NewExpression(new_expr) = unwrap_ast(expr) else {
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
                    .then(|| super::imports::map_command_symbol(m.property.name.as_str()))??
            }
            _ => return None,
        };
        Some((
            op,
            new_expr.arguments.first().and_then(|a| a.as_expression()),
        ))
    }

    pub(super) fn record_command_arg(
        &mut self,
        call: &CallExpression<'a>,
        arg: &Expression<'a>,
        via: Option<String>,
    ) -> bool {
        let arg = unwrap_ast(arg);
        if let Some((op, input)) = self.match_command_new(arg) {
            self.record_op(call.span, op, input, via);
            self.walk_nested_call_args(call);
            return true;
        }
        if let Expression::Identifier(id) = arg {
            let entries = self.lookup_command_var(id.name.as_str());
            if !entries.is_empty() {
                for (kind, captured) in entries {
                    let super::metadata::CommandKind::Item(op) = kind else {
                        continue;
                    };
                    if op == DynamoOpKind::Unknown {
                        self.unresolved_send_lines
                            .push(line_for_offset(self.source, call.span.start as usize));
                    } else {
                        self.record_captured_op(call.span, op, captured, via.clone());
                    }
                }
                self.walk_nested_call_args(call);
                return true;
            }
        }
        false
    }

    fn handle_wrapper_call(&mut self, call: &CallExpression<'a>, callee: &str) -> bool {
        let wrapper_op = self.wrapper_ops.get(callee).copied().or_else(|| {
            self.imports
                .custom_wrappers
                .contains(callee)
                .then_some(DynamoOpKind::Unknown)
        });
        let Some(default_op) = wrapper_op else {
            return false;
        };
        let arg0 = call.arguments.first().and_then(|a| a.as_expression());
        if arg0.is_some_and(|arg| self.record_command_arg(call, arg, Some(callee.to_owned()))) {
            return true;
        }
        self.record_op(call.span, default_op, arg0, Some(callee.to_owned()));
        self.walk_nested_call_args(call);
        true
    }

    pub(super) fn handle_call(&mut self, call: &CallExpression<'a>) -> bool {
        if let Expression::StaticMemberExpression(member) = &call.callee {
            let prop = member.property.name.as_str();
            if prop == "send" {
                return self.handle_send(call, &member.object);
            } else if matches!(prop, "map" | "forEach") {
                self.loop_depth += 1;
                walk::walk_call_expression(self, call);
                self.loop_depth -= 1;
                return true;
            } else if let Expression::Identifier(obj) = &member.object {
                if self.lookup_client_var(obj.name.as_str()) {
                    if let Some(op) = map_client_method(prop) {
                        let arg0 = call.arguments.first().and_then(|a| a.as_expression());
                        self.record_op(call.span, op, arg0, None);
                        self.walk_nested_call_args(call);
                        return true;
                    }
                }
            }
        }
        if let Some(callee_path) = member_callee_path(&call.callee) {
            if self.handle_wrapper_call(call, &callee_path) {
                return true;
            }
        }
        if let Some(op) = self.match_paginator_call(call) {
            let arg1 = call.arguments.get(1).and_then(|a| a.as_expression());
            self.record_op(call.span, op, arg1, None);
            self.walk_nested_call_args(call);
            return true;
        }
        false
    }
}
