//! Evaluate work in execution order. Ordinary wrappers evaluate all children,
//! while short-circuit operands and ternary branches can be skipped.
use super::{Expression, Flow, QueueVisitor};
use crate::extract_processor::work::{child_logger, uses_payload, Logging};
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, CallExpression, Class, ConditionalExpression,
    Function, ImportExpression, LogicalExpression, NewExpression, TaggedTemplateExpression,
    UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

pub(super) fn expression(visitor: &QueueVisitor<'_>, value: &Expression<'_>, idle: Flow) -> Flow {
    let mut work = Evaluation {
        visitor,
        result: Flow::Next,
        returned: idle == Flow::Exit,
    };
    work.visit_expression(value);
    match work.result {
        Flow::Next if work.returned => Flow::Unknown,
        result => result,
    }
}

struct Evaluation<'v, 'a> {
    visitor: &'v QueueVisitor<'a>,
    result: Flow,
    returned: bool,
}

impl Evaluation<'_, '_> {
    fn record(&mut self, effect: Flow) {
        if effect == Flow::Process || self.result == Flow::Next {
            self.result = effect;
        }
    }

    fn branch(&self, value: &Expression<'_>) -> Flow {
        expression(
            self.visitor,
            value,
            if self.returned {
                Flow::Exit
            } else {
                Flow::Next
            },
        )
    }
}

impl<'a> Visit<'a> for Evaluation<'_, '_> {
    fn visit_expression(&mut self, value: &Expression<'a>) {
        if self.result == Flow::Process {
            return;
        }
        let value = value.get_inner_expression();
        walk::walk_expression(self, value);
        if self.returned && self.result == Flow::Next && uses_payload(self.visitor, value) {
            self.record(Flow::Process);
        }
    }

    fn visit_logical_expression(&mut self, expr: &LogicalExpression<'a>) {
        // An && guard only tests the payload. Calls in it still run, and
        // the right operand inherits the surrounding return context.
        if expr.operator.is_and() {
            self.record(expression(self.visitor, &expr.left, Flow::Next));
        } else {
            self.visit_expression(&expr.left);
        }
        if self.result != Flow::Process && self.branch(&expr.right) != Flow::Next {
            self.record(Flow::Unknown);
        }
    }

    fn visit_conditional_expression(&mut self, expr: &ConditionalExpression<'a>) {
        self.record(expression(self.visitor, &expr.test, Flow::Next));
        let yes = self.branch(&expr.consequent);
        let no = self.branch(&expr.alternate);
        self.record(if yes == no { yes } else { Flow::Unknown });
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let Some(kind) = self.visitor.workers.work.logs.get(&call.span.end) else {
            self.record(Flow::Process);
            return;
        };
        // Log setup is observational too, but its arguments can still do work.
        let returned = std::mem::take(&mut self.returned);
        if let Some(member) = call.callee.get_member_expr() {
            let mut receiver = member.object();
            while let Some((parent, child)) = child_logger(receiver) {
                self.visit_arguments(&child.arguments);
                receiver = parent;
            }
        }
        self.visit_arguments(&call.arguments);
        self.returned = returned;
        let payload = || {
            call.arguments
                .iter()
                .any(|arg| uses_payload(self.visitor, arg))
        };
        let effect = match kind {
            Logging::Ambiguous => Flow::Unknown,
            Logging::Bare | Logging::UnknownReceiver if payload() => Flow::Unknown,
            Logging::UnknownReceiver => Flow::Process,
            _ if returned => Flow::Unknown,
            _ => Flow::Next,
        };
        self.record(effect);
    }

    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        if !expr.operator.is_logical() {
            walk::walk_assignment_expression(self, expr);
        }
        self.record(Flow::Unknown);
    }

    fn visit_new_expression(&mut self, expr: &NewExpression<'a>) {
        walk::walk_new_expression(self, expr);
        self.record(Flow::Unknown);
    }

    fn visit_update_expression(&mut self, _: &UpdateExpression<'a>) {
        self.record(Flow::Unknown);
    }

    fn visit_tagged_template_expression(&mut self, _: &TaggedTemplateExpression<'a>) {
        self.record(Flow::Process);
    }

    fn visit_import_expression(&mut self, _: &ImportExpression<'a>) {
        self.record(Flow::Unknown);
    }

    // Creating a closure does not execute its body.
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _: &Class<'a>) {
        self.record(Flow::Unknown);
    }
}
