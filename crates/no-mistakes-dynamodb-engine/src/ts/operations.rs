use crate::facts::DynamoOperationFact;
use oxc_span::Span;
use rustc_hash::FxHashMap;

// Speculative passes save and restore the call index with the facts.
#[derive(Default)]
pub(super) struct Operations {
    pub(super) facts: Vec<DynamoOperationFact>,
    by_call: FxHashMap<(u32, u32), Vec<usize>>,
}

impl Operations {
    pub(super) fn record(&mut self, span: Span, fact: DynamoOperationFact) {
        // A finalizer can replay the same call with different command inputs.
        let indices = self.by_call.entry((span.start, span.end)).or_default();
        if indices.iter().any(|&index| self.facts[index] == fact) {
            return;
        }
        indices.push(self.facts.len());
        self.facts.push(fact);
    }
}
