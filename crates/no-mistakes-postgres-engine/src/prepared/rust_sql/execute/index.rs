use crate::{EmbeddedSqlCall, RustSqlExecution};
use std::collections::HashMap;

pub(in crate::prepared::rust_sql) struct Executions<'a> {
    calls: &'a mut Vec<EmbeddedSqlCall>,
    origins: HashMap<u32, usize>,
    transactions: HashMap<u32, Vec<usize>>,
    pub(in crate::prepared::rust_sql) executions: Vec<RustSqlExecution>,
    // Only the unbounded-identifier rule reads executions; without it the
    // records are never built, while every shared call update still runs.
    pub(in crate::prepared::rust_sql) record: bool,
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
            executions: Vec::new(),
            record: true,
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

    pub(super) fn track(&mut self, id: u32, index: usize) {
        self.transactions.entry(id).or_default().push(index);
    }

    pub(super) fn escape(&mut self, start: u32) {
        if let Some((_, call)) = self.lookup(start) {
            call.execution_escaped = true;
        }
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
