//! Queries that are passed as an object, `{ text, values }`, or as a choice.
//!
//! The walk reads each one as it reads the same text passed plainly. These records
//! stay apart from the calls, which the rules that do not judge objects share.

use crate::embedded::{
    CallSqlFragment, EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlKind, EmbeddedSqlVariant,
};

mod uses;
pub(super) use uses::{collect as collect_uses, Held};

/// One way a query can be written, with a marker for each part that is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryStart {
    /// A single INSERT of repeated bind tuples, with no expression that can construct JSON keys.
    pub bind_rows_only: bool,
    pub sql: String,
    /// More text may follow.
    pub open: bool,
}

/// One text the query can be, read as the argument of its own call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryArm {
    pub call: EmbeddedSqlCall,
    pub fragments: Vec<CallSqlFragment>,
    /// Every way the text can be written, where the other fields do not say it.
    pub starts: Vec<QueryStart>,
    /// Lines of the imported-helper calls that completed the text.
    pub lines: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObjectQuery {
    /// The arms of a choice, or the one query.
    pub arms: Vec<QueryArm>,
    /// An arm is an object literal, or names an object declared elsewhere.
    pub object: bool,
    /// An arm names an object that is declared elsewhere.
    pub(super) named: bool,
    /// Something else may have changed a named object, so only the start of its text
    /// is judged.
    pub(super) start_only: bool,
    /// The shared call was replaced with what was read here.
    pub(super) applied: bool,
    /// The argument the query is read from in the call that runs it.
    pub(super) sql_index: usize,
}

impl ObjectQuery {
    /// `call` with the text of the object, when the walk read nothing of it.
    pub(super) fn read(
        &self,
        call: &EmbeddedSqlCall,
    ) -> Option<(EmbeddedSqlCall, Vec<CallSqlFragment>)> {
        if !self.object || self.start_only || call.sql_text.is_some() || !call.variants.is_empty() {
            return None;
        }
        let fragments = self.arms.iter().flat_map(|arm| arm.fragments.clone());
        Some((self.replace(call), fragments.collect()))
    }

    fn replace(&self, call: &EmbeddedSqlCall) -> EmbeddedSqlCall {
        let text = match self.arms.as_slice() {
            [arm] => arm.call.clone(),
            arms => choice(arms),
        };
        EmbeddedSqlCall {
            sql_text: text.sql_text,
            kind: text.kind,
            declaration_line: text.declaration_line,
            sql_source_positions: text.sql_source_positions,
            sql_source_offsets: text.sql_source_offsets,
            recovered_placeholder_positions: text.recovered_placeholder_positions,
            variants: text.variants,
            ..call.clone()
        }
    }

    /// Whether other code may have added to the text of a named object.
    pub fn may_grow(&self) -> bool {
        self.start_only
    }
}

/// Every text of `arms` as a variant. One that was not read leaves the list open.
fn choice(arms: &[QueryArm]) -> EmbeddedSqlCall {
    let mut variants = Vec::new();
    let mut open = false;
    for QueryArm { call, .. } in arms {
        open |= call.is_unanalyzable();
        let whole = call.sql_text.iter().map(|sql| EmbeddedSqlVariant {
            sql_text: sql.clone(),
            line: call.declaration_line.unwrap_or(call.line),
            sql_source_positions: call.sql_source_positions.clone(),
            recovered_placeholder_positions: call.recovered_placeholder_positions.clone(),
            ..Default::default()
        });
        let read = call.variants.iter().cloned();
        for variant in read.chain(whole.filter(|_| call.variants.is_empty())) {
            EmbeddedSqlVariant::push_unique(&mut variants, variant);
        }
    }
    for variant in &mut variants {
        variant.lookup_disjoint &= !open;
        variant.variants_truncated |= open;
    }
    EmbeddedSqlCall {
        kind: EmbeddedSqlKind::Dynamic,
        variants,
        ..Default::default()
    }
}

impl EmbeddedSqlFileFacts {
    /// The call at `index` and its fragments with the text of its object query.
    #[doc(hidden)]
    pub fn read_object_query(
        &self,
        index: usize,
    ) -> Option<(EmbeddedSqlCall, Vec<CallSqlFragment>)> {
        let query = self.object_queries.get(self.call_spans.get(index)?)?;
        query.read(self.calls.get(index)?)
    }

    /// Put the text of an arm in place once its imported pieces are known.
    #[doc(hidden)]
    pub fn complete_object_query(
        &mut self,
        span: (u32, u32),
        arm: usize,
        completed: EmbeddedSqlCall,
        lines: Vec<u32>,
    ) {
        // The object may have been dropped, because it can change out of order.
        let Some(query) = self.object_queries.get_mut(&span) else {
            return;
        };
        let mut starts = std::mem::take(&mut query.arms[arm].starts);
        if !completed.is_unanalyzable() {
            starts.clear();
        }
        query.arms[arm] = QueryArm {
            call: completed,
            fragments: Vec::new(),
            starts,
            lines,
        };
        let index = self.call_spans.iter().position(|found| *found == span);
        if let Some(index) = index.filter(|_| query.applied) {
            self.calls[index] = query.replace(&self.calls[index]);
            if !self.calls[index].is_unanalyzable() {
                self.call_fragments.remove(&span);
            }
        }
    }
}
