//! Expression and assignment walking helpers.

use super::super::facts::{FnId, KeyWrite, KeyWriteKind, OuterWrite, SymId, WriteKind};
use super::body::ExtractCtx;
use super::callee::{static_member_name, unwrap_expr};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentOperator, AssignmentTarget, BinaryOperator, ChainElement,
    Expression, UnaryOperator,
};

impl ExtractCtx<'_, '_> {
    pub(super) fn walk_expr(
        &mut self,
        fn_id: FnId,
        raw: &Expression<'_>,
        conditional: bool,
        in_guard: bool,
        sink: Option<&str>,
    ) {
        let expr = unwrap_expr(raw);
        match expr {
            Expression::CallExpression(call) => self.walk_call(fn_id, call, sink),
            Expression::NewExpression(new_e) => {
                if matches!(unwrap_expr(&new_e.callee), Expression::Identifier(id) if id.name == "Headers")
                {
                    self.scan_new_headers(fn_id, &new_e.arguments, new_e.span.start as usize);
                } else {
                    for arg in &new_e.arguments {
                        if let Some(inner) = arg.as_expression() {
                            self.walk_expr(fn_id, inner, conditional, in_guard, sink);
                        }
                    }
                }
            }
            Expression::AssignmentExpression(assign) => {
                self.walk_assign(fn_id, assign, conditional, in_guard, sink);
            }
            Expression::ObjectExpression(obj) => self.scan_object_keys(fn_id, obj, sink, false),
            Expression::ArrayExpression(arr) => {
                for elem in &arr.elements {
                    if let Some(inner) = elem.as_expression() {
                        self.walk_expr(fn_id, inner, conditional, in_guard, sink);
                    }
                }
            }
            Expression::AwaitExpression(await_e) => {
                self.walk_expr(fn_id, &await_e.argument, conditional, in_guard, sink);
            }
            Expression::ConditionalExpression(cond) => {
                self.walk_expr(fn_id, &cond.test, conditional, in_guard, sink);
                self.walk_expr(fn_id, &cond.consequent, true, in_guard, sink);
                self.walk_expr(fn_id, &cond.alternate, true, in_guard, sink);
            }
            Expression::LogicalExpression(logic) => {
                self.walk_expr(fn_id, &logic.left, conditional, in_guard, sink);
                self.walk_expr(fn_id, &logic.right, true, in_guard, sink);
            }
            Expression::SequenceExpression(seq) => {
                for inner in &seq.expressions {
                    self.walk_expr(fn_id, inner, conditional, in_guard, sink);
                }
            }
            Expression::ChainExpression(chain) => {
                if let ChainElement::CallExpression(call) = &chain.expression {
                    self.walk_call(fn_id, call, sink);
                }
            }
            Expression::TemplateLiteral(tpl) => {
                for inner in &tpl.expressions {
                    self.walk_expr(fn_id, inner, conditional, in_guard, sink);
                }
            }
            Expression::BinaryExpression(bin) => {
                self.walk_expr(fn_id, &bin.left, conditional, in_guard, sink);
                self.walk_expr(fn_id, &bin.right, conditional, in_guard, sink);
            }
            Expression::ArrowFunctionExpression(arrow) => {
                self.extract_arrow(fn_id, arrow, None);
            }
            Expression::FunctionExpression(func) => {
                self.extract_fn_expr(fn_id, func, None);
            }
            _ => {}
        }
    }

    fn walk_assign(
        &mut self,
        fn_id: FnId,
        assign: &AssignmentExpression<'_>,
        conditional: bool,
        in_guard: bool,
        sink: Option<&str>,
    ) {
        let guarded = in_guard
            || matches!(
                assign.operator,
                AssignmentOperator::LogicalNullish | AssignmentOperator::LogicalOr
            );
        let value = self.expr_fact(fn_id, &assign.right);
        let line = assign.span.start as usize;
        match &assign.left {
            AssignmentTarget::AssignmentTargetIdentifier(id) => {
                if let Some(sym) = self.scoping.get_reference(id.reference_id()).symbol_id() {
                    let kind = if guarded {
                        WriteKind::GuardedLazy
                    } else if conditional {
                        WriteKind::Conditional
                    } else {
                        WriteKind::Unconditional
                    };
                    self.facts.functions[fn_id].outer_writes.push(OuterWrite {
                        symbol: sym.index() as SymId,
                        value,
                        kind,
                        line,
                    });
                }
            }
            left => {
                if let Some(member) = left.as_member_expression() {
                    let kind = static_member_name(member)
                        .map_or(KeyWriteKind::DynamicField, KeyWriteKind::Field);
                    self.facts.functions[fn_id].key_writes.push(KeyWrite {
                        kind,
                        value,
                        line,
                        sink: sink.map(str::to_owned),
                        guarded,
                    });
                }
            }
        }
        self.walk_expr(fn_id, &assign.right, conditional, in_guard, sink);
    }
}

pub(super) fn is_negated_guard(expr: &Expression<'_>) -> bool {
    match unwrap_expr(expr) {
        Expression::UnaryExpression(unary) => matches!(unary.operator, UnaryOperator::LogicalNot),
        Expression::BinaryExpression(bin) => matches!(
            bin.operator,
            BinaryOperator::Equality | BinaryOperator::StrictEquality
        ),
        _ => false,
    }
}
