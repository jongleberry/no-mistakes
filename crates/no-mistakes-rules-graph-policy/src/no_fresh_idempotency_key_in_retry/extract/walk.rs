//! Assignment extraction helpers.

use super::super::facts::{KeyWrite, KeyWriteKind, OuterWrite, WriteKind};
use super::body::ExtractCtx;
use super::callee::static_member_name;
use oxc_ast::ast::AssignmentExpression;

impl ExtractCtx<'_, '_> {
    pub(super) fn record_assignment(&mut self, assign: &AssignmentExpression<'_>) {
        let fn_id = self.frame.id;
        let (symbol, kind) = self.assignment(&assign.left, assign.operator);
        let value = self.expr_fact(fn_id, &assign.right);
        self.mark_mutated_expr(&assign.right);
        let line = assign.span.start as usize;
        if let Some(member) = assign.left.as_member_expression() {
            self.mark_mutated_expr(member.object());
            let field =
                static_member_name(member).map_or(KeyWriteKind::DynamicField, KeyWriteKind::Field);
            self.facts.functions[fn_id].key_writes.push(KeyWrite {
                offset: assign.span.start,
                kind: field,
                value,
                line,
                sink: self.frame.sink.clone(),
                member: symbol.map(|sym| (sym, assign.span.end)),
                lazy: matches!(kind, WriteKind::Lazy(_)),
                uncertain: kind == WriteKind::Conditional,
            });
        } else if let Some(symbol) = symbol {
            self.facts.mutated_params.insert(symbol);
            self.facts.functions[fn_id].outer_writes.push(OuterWrite {
                symbol,
                value,
                kind,
                offset: assign.span.end,
            });
        }
    }
}
