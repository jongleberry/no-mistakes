use crate::EmbeddedSqlCall;
use std::collections::HashMap;

pub(in crate::prepared::rust_sql) struct Executions<'a> {
    calls: &'a mut Vec<EmbeddedSqlCall>,
    origins: HashMap<u32, usize>,
    transactions: HashMap<u32, Vec<usize>>,
    #[cfg(any(test, feature = "test-instrumentation"))]
    pub(super) work: usize,
}

impl<'a> Executions<'a> {
    pub(super) fn new(calls: &'a mut Vec<EmbeddedSqlCall>) -> Self {
        // Execution ranges can move to the await site. Keep the original offsets.
        let origins = calls
            .iter()
            .enumerate()
            .map(|(i, call)| (call.execution_range.0, i))
            .collect();
        Self {
            calls,
            origins,
            transactions: HashMap::new(),
            #[cfg(any(test, feature = "test-instrumentation"))]
            work: 0,
        }
    }

    pub(super) fn lookup(&mut self, start: u32) -> Option<(usize, &mut EmbeddedSqlCall)> {
        #[cfg(any(test, feature = "test-instrumentation"))]
        {
            self.work += 1;
        }
        let index = *self.origins.get(&start)?;
        Some((index, &mut self.calls[index]))
    }

    pub(super) fn lookup_or_insert(
        &mut self,
        start: u32,
        make: impl FnOnce() -> EmbeddedSqlCall,
    ) -> (usize, &mut EmbeddedSqlCall) {
        #[cfg(any(test, feature = "test-instrumentation"))]
        {
            self.work += 1;
        }
        let index = if let Some(index) = self.origins.get(&start) {
            *index
        } else {
            let index = self.calls.len();
            self.calls.push(make());
            self.origins.insert(start, index);
            index
        };
        (index, &mut self.calls[index])
    }

    pub(super) fn track(&mut self, id: u32, index: usize) {
        self.transactions.entry(id).or_default().push(index);
    }

    pub(super) fn obscure(&mut self, ids: &[u32]) {
        // Drain only proofs established so far. Later awaits can establish new ones.
        for id in ids {
            for index in self.transactions.remove(id).unwrap_or_default() {
                #[cfg(any(test, feature = "test-instrumentation"))]
                {
                    self.work += 1;
                }
                let call = &mut self.calls[index];
                call.executor_transaction_known = false;
                call.execution_unconditional = false;
            }
        }
    }
}
