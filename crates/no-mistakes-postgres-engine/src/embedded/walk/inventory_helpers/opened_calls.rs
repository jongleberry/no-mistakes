//! The calls recorded for the uses that the opened-transaction walk finds.

use super::super::ScopeVisitor;
use super::opened::property;
use super::{ExecutorSlot, HelperCallee, InventoryEffect, InventoryHelperInvocation};
use crate::embedded::EmbeddedSqlCall;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;

/// See `InventoryHelpers::left_slots`.
type LeftSlots = FxHashMap<((u32, u32), ExecutorSlot), bool>;

impl ScopeVisitor<'_> {
    /// Whether the call at `span` already reports what it passes in `slot`. The
    /// recorder does not know the copy that a gap belongs to, so that is added.
    pub(super) fn records_slot(
        &mut self,
        span: (u32, u32),
        slot: &ExecutorSlot,
        gap: Option<(u32, u32)>,
    ) -> bool {
        self.note_gap_line(gap);
        let mut recorded = false;
        for invocation in &mut self.inventory_helper_invocations {
            let library = invocation
                .callee
                .as_ref()
                .is_some_and(|c| c.library(&self.inventory_helpers.library));
            if !library
                && invocation.span == span
                && invocation.slot.as_ref().is_none_or(|own| own == slot)
            {
                invocation.gap = invocation.gap.or(gap);
                recorded = true;
            }
        }
        recorded
    }

    /// Apply what the walks found about later entries to the recorded calls: without
    /// its slot, an invocation is a gap. A helper's own parameter is read by its
    /// summary, a transaction opened here by the walk that gives `opened`.
    pub(super) fn leave_slots(&mut self, opened: &LeftSlots) {
        let summaries = &self.inventory_helpers.left_slots;
        self.inventory_helper_invocations.retain_mut(|invocation| {
            let Some(slot) = &invocation.slot else {
                return true;
            };
            let entry = (invocation.span, slot.clone());
            match opened.get(&entry).or_else(|| summaries.get(&entry)) {
                Some(true) => false,
                Some(false) => {
                    invocation.slot = None;
                    true
                }
                None => true,
            }
        });
    }

    fn note_gap_line(&mut self, gap: Option<(u32, u32)>) {
        if let Some(span) = gap {
            let line = byte_offset_to_line(self.source, span.0 as usize);
            self.inventory_helpers.call_lines.insert(span, line);
            self.note_opened_value(span);
        }
    }

    // A copied executor may escape at a bare reference rather than at a
    // call. Label just the identifier from its recorded syntax span.
    fn note_opened_value(&mut self, span: (u32, u32)) {
        let value = &self.source[span.0 as usize..span.1 as usize];
        if oxc_syntax::identifier::is_identifier_name(value) {
            self.inventory_helpers
                .call_names
                .insert(span, value.to_owned());
        }
    }

    pub(super) fn enclosing_transaction(&self, offset: u32) -> Option<u32> {
        self.scoped
            .transactions
            .values()
            .flatten()
            .filter(|scope| scope.start <= offset && offset < scope.end)
            .map(|scope| scope.start)
            .max()
    }

    // An invocation without a callee or a slot resolves to a gap at `gap`, else at its span.
    pub(super) fn push_opened(
        &mut self,
        span: (u32, u32),
        gap: Option<(u32, u32)>,
        callee: Option<HelperCallee>,
        slot: Option<ExecutorSlot>,
    ) {
        self.note_opened_value(span);
        let owner = self.enclosing_transaction(span.0);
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
            gap,
            sql: Default::default(),
        };
        self.note_gap_line(gap);
        // The invocations of one call are resolved together, so they stay adjacent.
        let same_call = self
            .inventory_helper_invocations
            .iter()
            .rposition(|other| other.span == span);
        let at = same_call.map_or(self.inventory_helper_invocations.len(), |last| last + 1);
        self.inventory_helper_invocations.insert(at, invocation);
    }
}

// The call recorder reads every static non-computed key of a spread-free
// `const` options object in the function that declares it, not nested holders.
#[expect(
    clippy::type_complexity,
    reason = "the parts of one effect, taken apart at once"
)]
pub(super) fn option_call(
    effect: &InventoryEffect,
) -> Option<(
    (u32, u32),
    Option<(u32, u32)>,
    &Option<HelperCallee>,
    &ExecutorSlot,
)> {
    match effect {
        InventoryEffect::ForwardCall {
            origin,
            call_span,
            gap,
            callee,
            target_slot:
                slot @ (ExecutorSlot::Positional(_)
                | ExecutorSlot::OptionProperty(..)
                | ExecutorSlot::OptionHolder(..)),
            ..
        } if property(origin).is_none_or(|property| property == "query") => {
            Some((*call_span, *gap, callee, slot))
        }
        _ => None,
    }
}
