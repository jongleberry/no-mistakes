//! Expression and assignment walking helpers.

use super::super::facts::{KeyWrite, KeyWriteKind, OuterWrite, SymId, WriteKind};
use super::body::ExtractCtx;
use super::callee::static_member_name;
use oxc_ast::ast::{AssignmentExpression, AssignmentOperator, AssignmentTarget};

impl ExtractCtx<'_, '_> {
    pub(super) fn record_assignment(&mut self, assign: &AssignmentExpression<'_>) {
        let fn_id = self.frame.id;
        let conditional = self.frame.conditional > 0;
        let in_guard = self.frame.guard.as_ref();
        let place = self.assignment_place(&assign.left);
        let lazy = matches!(
            assign.operator,
            AssignmentOperator::LogicalNullish | AssignmentOperator::LogicalOr
        ) || (place.is_some() && place.as_ref() == in_guard);
        let kind = if lazy {
            self.lazy_kind(place.as_ref())
        } else if conditional || assign.operator != AssignmentOperator::Assign {
            WriteKind::Conditional
        } else {
            WriteKind::Unconditional
        };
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
                if kind != WriteKind::GuardedLazy {
                    if let Some(member) = left.as_member_expression() {
                        let kind_of_write = kind;
                        let uncertain = kind == WriteKind::Conditional;
                        let kind = static_member_name(member)
                            .map_or(KeyWriteKind::DynamicField, KeyWriteKind::Field);
                        self.facts.functions[fn_id].key_writes.push(KeyWrite {
                            kind,
                            value,
                            line,
                            sink: self.frame.sink.clone(),
                            lazy: if let WriteKind::Lazy(sym) = kind_of_write {
                                Some(sym)
                            } else {
                                None
                            },
                            uncertain,
                        });
                    }
                }
            }
        }
    }
}
