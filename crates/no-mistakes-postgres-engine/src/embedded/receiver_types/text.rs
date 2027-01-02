//! Hold the walk's finalized query evidence until the import has a unique origin.
use crate::embedded::{
    walk::{outputs::Execution, CollectedCalls},
    CallSqlFragment, EmbeddedSqlCall, EmbeddedSqlFileFacts, ObjectQuery, QueryStart,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedQueryText {
    object: Option<ObjectQuery>,
    fragments: Option<Vec<CallSqlFragment>>,
    starts: Option<Vec<QueryStart>>,
    execution: Option<Execution>,
}

pub(crate) fn defer(collected: &mut CollectedCalls) {
    for (&seq, (span, _)) in &collected.typed.named_calls {
        let text = NamedQueryText {
            object: collected.object_queries.remove(span),
            fragments: collected.call_fragments.remove(span),
            starts: collected.query_starts.remove(span),
            execution: collected
                .sql_outputs
                .as_mut()
                .and_then(|outputs| outputs.executions.remove(span)),
        };
        if text.object.is_some()
            || text.fragments.is_some()
            || text.starts.is_some()
            || text.execution.is_some()
        {
            collected.typed.named_text.insert(seq, text);
        }
    }
}

impl NamedQueryText {
    #[doc(hidden)]
    pub fn has_object(&self) -> bool {
        self.object.is_some()
    }

    pub(crate) fn apply(
        self,
        facts: &mut EmbeddedSqlFileFacts,
        span: (u32, u32),
        call: &EmbeddedSqlCall,
    ) {
        // Ambiguous exports are promoted only to report the unresolved call.
        if call
            .unproven_receiver_evidence
            .as_ref()
            .is_some_and(|e| e.ambiguous_export)
        {
            return;
        }
        if let Some(object) = self.object {
            facts.object_queries.insert(span, object);
        }
        if let Some(fragments) = self.fragments {
            facts.call_fragments.insert(span, fragments);
        }
        if let Some(starts) = self.starts {
            facts.query_starts.insert(span, starts);
        }
        if let (Some(outputs), Some(execution)) = (&mut facts.sql_outputs, self.execution) {
            outputs.executions.insert(span, execution);
        }
    }
}
