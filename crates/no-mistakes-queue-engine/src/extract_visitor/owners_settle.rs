use super::WorkerOwners;
use crate::extract_model::FileData;
use no_mistakes_ts_facts::fx::FxHashMap;

impl WorkerOwners {
    /// A declaration that recorded no worker owns nothing.
    pub(crate) fn settle(&mut self, facts: &mut FileData, recorded: &FxHashMap<u32, usize>) {
        for (at, worker) in self.producers.drain(..) {
            facts.producers[at].worker_index = recorded.get(&worker).copied();
        }
        for (at, worker) in self.imported_senders.drain(..) {
            if let Some(context) = &mut facts.returned.senders.calls[at].context {
                context.worker_index = recorded.get(&worker).copied();
            }
        }
        for (at, worker) in self.senders.drain(..) {
            facts.returned.calls[at].worker_index = recorded.get(&worker).copied();
        }
        for (at, worker) in self.wrappers.drain(..) {
            facts.enqueue_wrappers[at].worker_index = recorded.get(&worker).copied();
        }
        for (worker, call) in self.sweeps.drain(..) {
            if let Some(&index) = recorded.get(&worker) {
                facts.workers[index].sweep_calls.push(call);
            }
        }
        for pending in &mut facts.publishers.workers {
            (pending.local_all_jobs, pending.imported) =
                self.settle_dispatch(&pending.start, &mut pending.worker);
        }
        for (start, &index) in recorded {
            let (all, imported) = self.settle_dispatch(start, &mut facts.workers[index]);
            if all {
                facts.local_all_jobs.insert(index);
            }
            if let Some(modules) = imported {
                facts.processor_alternatives.insert(index, modules);
            }
        }
    }

    fn settle_dispatch(
        &mut self,
        start: &u32,
        worker: &mut crate::extract_model::WorkerSite,
    ) -> (bool, Option<Vec<crate::extract_model::ProcessorModule>>) {
        // A wrapper proven to discard its callback leaves the worker a
        // wildcard with no jobs. What it registers instead is unknown.
        if self.discarded_callbacks.contains(start) {
            return (false, None);
        }
        worker.jobs = self.jobs.remove(start).unwrap_or_default();
        worker.jobs.sort();
        worker.jobs.dedup();
        worker.job_imports = self.job_imports.remove(start).unwrap_or_default();
        worker.job_imports.sort();
        worker.job_imports.dedup();
        worker.dispatch_read = worker.local_processor && self.read.contains(start);
        worker.dispatch_uncertain = self.dynamic.contains(start) || self.unread.contains(start);

        let mut all = false;
        // The union of literal matches is exhaustive only when each
        // possible local body contributed its own filter.
        let mut open = self.fallback.contains(start);
        for body in self.alternatives.get(start).into_iter().flatten() {
            if !self.entered.contains(body) {
                worker.dispatch_uncertain = true;
            } else if !self.filtered.contains(body) && !self.uncertain_bodies.contains(body) {
                all = true;
                open = true;
            }
        }
        let imported = self.imported.remove(start);
        // Resolving a pending name must not close another arm's fallback.
        worker.dynamic_dispatch = worker.dispatch_uncertain || open;
        worker.wildcard = worker.dynamic_dispatch || (worker.jobs.is_empty() && imported.is_none());
        (all, imported)
    }
}
