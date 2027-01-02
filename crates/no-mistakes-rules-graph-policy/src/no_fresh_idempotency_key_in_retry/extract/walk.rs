//! Assignment extraction helpers.

use super::super::facts::{KeyWrite, KeyWriteKind, OuterWrite, SymId, WriteKind};
use super::body::ExtractCtx;
use super::callee::static_member_name;
use oxc_ast::ast::{AssignmentExpression, AssignmentTarget};

impl ExtractCtx<'_, '_> {
    pub(super) fn record_assignment(&mut self, assign: &AssignmentExpression<'_>) {
        let fn_id = self.frame.id;
        let kind = self.assignment_kind(&assign.left, assign.operator);
        let value = self.expr_fact(fn_id, &assign.right);
        let line = assign.span.start as usize;
        match &assign.left {
            AssignmentTarget::AssignmentTargetIdentifier(id) => {
                if let Some(sym) = self.scoping.get_reference(id.reference_id()).symbol_id() {
                    self.facts.functions[fn_id].outer_writes.push(OuterWrite {
                        symbol: sym.index() as SymId,
                        value,
                        kind,
                        offset: assign.span.end,
                    });
                }
            }
            left => {
                if let Some(member) = left.as_member_expression() {
                    let target = self.member_symbol(left).map(|sym| (sym, assign.span.end));
                    let field = static_member_name(member)
                        .map_or(KeyWriteKind::DynamicField, KeyWriteKind::Field);
                    self.facts.functions[fn_id].key_writes.push(KeyWrite {
                        offset: assign.span.start,
                        kind: field,
                        value,
                        line,
                        sink: self.frame.sink.clone(),
                        member: target,
                        lazy: matches!(kind, WriteKind::Lazy(_)),
                        uncertain: kind == WriteKind::Conditional,
                    });
                }
            }
        }
    }
}
