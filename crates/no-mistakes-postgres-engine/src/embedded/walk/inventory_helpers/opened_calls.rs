//! The calls recorded for the uses that the opened-transaction walk finds.

use super::super::ScopeVisitor;
use super::opened::property;
use super::{ExecutorSlot, HelperCallee, InventoryEffect, InventoryHelperInvocation};
use crate::embedded::EmbeddedSqlCall;
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;

impl ScopeVisitor<'_> {
    /// Whether the call at `span` already reports what it passes in `slot`.
    pub(super) fn records_slot(&self, span: (u32, u32), slot: &ExecutorSlot) -> bool {
        self.inventory_helper_invocations
            .iter()
            .filter(|invocation| invocation.span == span)
            .any(|invocation| invocation.slot.as_ref().is_none_or(|own| own == slot))
    }

    // An invocation without a callee or a slot resolves to a gap at its span.
    pub(super) fn push_opened(
        &mut self,
        span: (u32, u32),
        callee: Option<HelperCallee>,
        slot: Option<ExecutorSlot>,
    ) {
        let owner = self
            .scoped
            .transactions
            .values()
            .flatten()
            .filter(|scope| scope.start <= span.0 && span.0 < scope.end)
            .map(|scope| scope.start)
            .max();
        let relative_owners = self
            .provisional
            .iter()
            .find(|pending| Some(pending.start) == owner)
            .map_or_else(Vec::new, |pending| pending.owners.clone());
        let invocation = InventoryHelperInvocation {
            callee,
            slot,
            relative_owners,
            call: EmbeddedSqlCall {
                transaction_id: owner,
                line: byte_offset_to_line(self.source, span.0 as usize),
                execution_range: span,
                ..Default::default()
            },
            span,
            sql: Default::default(),
        };
        // The invocations of one call are resolved together, so they stay adjacent.
        let same_call = self
            .inventory_helper_invocations
            .iter()
            .rposition(|other| other.span == span);
        let at = same_call.map_or(self.inventory_helper_invocations.len(), |last| last + 1);
        self.inventory_helper_invocations.insert(at, invocation);
    }
}

// The call recorder reads an options variable only by its configured property
// names, in the function that declares it, and not through a spread.
pub(super) fn option_call(
    effect: &InventoryEffect,
) -> Option<((u32, u32), &Option<HelperCallee>, &ExecutorSlot)> {
    match effect {
        InventoryEffect::ForwardCall {
            origin,
            call_span,
            callee,
            target_slot: slot @ (ExecutorSlot::OptionProperty(..) | ExecutorSlot::OptionHolder(..)),
            ..
        } if property(origin).is_none_or(|property| property == "query") => {
            Some((*call_span, callee, slot))
        }
        _ => None,
    }
}
