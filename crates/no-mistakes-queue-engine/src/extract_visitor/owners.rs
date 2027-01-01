//! Which worker the walk is inside, and what it noted for that worker.
//!
//! A processor can be declared before its worker, and the pre-pass also sees
//! declarations that the walk rejects. A worker is therefore named by where its
//! declaration starts, and becomes an index into `facts.workers` only in
//! [`WorkerOwners::settle`], after the walk has recorded every worker. Its
//! caller supplies the one declaration-start-to-index map.
use crate::extract_model::{FileData, ProcessorModule, SweepCall};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use std::ops::Range;

#[derive(Default)]
pub(crate) struct WorkerOwners {
    pub(super) dead: Vec<oxc_span::Span>,
    stack: Vec<(u32, Vec<u32>)>,
    pub(super) alternatives: FxHashMap<u32, Vec<u32>>,
    pub(super) imported: FxHashMap<u32, Vec<ProcessorModule>>,
    pub(super) unread: FxHashSet<u32>,
    entered: FxHashSet<u32>,
    uncertain_bodies: FxHashSet<u32>,
    filtered: FxHashSet<u32>,
    fallback: FxHashSet<u32>,
    pub(crate) literal_depth: Option<usize>,
    pub(super) discarded_callbacks: FxHashSet<u32>,
    read: FxHashSet<u32>,
    jobs: FxHashMap<u32, Vec<String>>,
    job_imports: FxHashMap<u32, Vec<String>>,
    dynamic: FxHashSet<u32>,
    pub(crate) work: crate::extract_processor::work::Work,
    pub(crate) observations: FxHashSet<u32>,
    producers: Vec<(usize, u32)>,
    imported_senders: Vec<(usize, u32)>,
    senders: Vec<(usize, u32)>,
    wrappers: Vec<(usize, u32)>,
    sweeps: Vec<(u32, SweepCall)>,
}

impl WorkerOwners {
    pub(crate) fn enter(&mut self, body: u32, starts: Vec<u32>) {
        self.entered.insert(body);
        self.read.extend(&starts);
        self.stack.push((body, starts));
    }

    pub(crate) fn leave(&mut self) {
        self.stack.pop();
    }

    pub(crate) fn inside(&self) -> bool {
        !self.stack.is_empty()
    }

    pub(crate) fn shared_processor(&self) -> bool {
        self.stack
            .last()
            .is_some_and(|(_, owners)| owners.len() > 1)
    }

    pub(crate) fn note_job(&mut self, job: String) {
        let Some((body, owners)) = self.stack.last() else {
            return;
        };
        self.filtered.insert(*body);
        for &worker in owners {
            self.jobs.entry(worker).or_default().push(job.clone());
        }
    }

    pub(crate) fn note_job_import(&mut self, local: String) {
        let Some((body, owners)) = self.stack.last() else {
            return;
        };
        self.filtered.insert(*body);
        for &worker in owners {
            self.job_imports
                .entry(worker)
                .or_default()
                .push(local.clone());
        }
    }

    pub(crate) fn note_fallback(&mut self) {
        if let Some((body, owners)) = self.stack.last() {
            if self.filtered.contains(body) && !self.uncertain_bodies.contains(body) {
                self.fallback.extend(owners);
            }
        }
    }

    pub(crate) fn note_dynamic(&mut self) {
        if let Some((body, owners)) = self.stack.last() {
            self.uncertain_bodies.insert(*body);
            self.dynamic.extend(owners);
        }
    }

    // Dispatch belongs to every registration. A producer or sweep needs
    // one enclosing queue and cannot pick an arbitrary registration.
    fn unique_owner(&self) -> Option<u32> {
        let [worker] = self.stack.last()?.1.as_slice() else {
            return None;
        };
        Some(*worker)
    }

    pub(crate) fn own_producers(&mut self, producers: Range<usize>) {
        if let Some(worker) = self.unique_owner() {
            self.producers.extend(producers.map(|at| (at, worker)));
        }
    }

    pub(crate) fn own_imported_sender(&mut self, index: usize) {
        if let Some(worker) = self.unique_owner() {
            self.imported_senders.push((index, worker));
        }
    }

    pub(crate) fn own_sender(&mut self, index: usize) {
        if let Some(worker) = self.unique_owner() {
            self.senders.push((index, worker));
        }
    }

    pub(crate) fn own_wrapper(&mut self, wrapper: usize) {
        if let Some(worker) = self.unique_owner() {
            self.wrappers.push((wrapper, worker));
        }
    }

    pub(crate) fn note_sweep(&mut self, call: SweepCall) {
        if let Some(worker) = self.unique_owner() {
            self.sweeps.push((worker, call));
        }
    }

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
        for (start, _, worker) in &mut facts.publishers.workers {
            self.settle_dispatch(start, worker);
        }
        for (start, &index) in recorded {
            let worker = &mut facts.workers[index];
            if !self.settle_dispatch(start, worker) {
                continue;
            }
            // The union of literal matches is exhaustive only when each
            // possible local body contributed its own filter.
            let mut open = self.fallback.contains(start);
            for body in self.alternatives.get(start).into_iter().flatten() {
                if !self.entered.contains(body) {
                    worker.dispatch_uncertain = true;
                } else if !self.filtered.contains(body) && !self.uncertain_bodies.contains(body) {
                    facts.local_all_jobs.insert(index);
                    open = true;
                }
            }
            let imported = self.imported.remove(start);
            // Resolving a pending name must not close another arm's fallback.
            worker.dynamic_dispatch = worker.dispatch_uncertain || open;
            worker.wildcard =
                worker.dynamic_dispatch || (worker.jobs.is_empty() && imported.is_none());
            if let Some(modules) = imported {
                facts.processor_alternatives.insert(index, modules);
            }
        }
    }

    fn settle_dispatch(
        &mut self,
        start: &u32,
        worker: &mut crate::extract_model::WorkerSite,
    ) -> bool {
        // A wrapper proven to discard its callback leaves the worker a
        // wildcard with no jobs. What it registers instead is unknown.
        if self.discarded_callbacks.contains(start) {
            return false;
        }
        worker.jobs = self.jobs.remove(start).unwrap_or_default();
        worker.jobs.sort();
        worker.jobs.dedup();
        worker.job_imports = self.job_imports.remove(start).unwrap_or_default();
        worker.job_imports.sort();
        worker.job_imports.dedup();
        worker.dispatch_read = worker.local_processor && self.read.contains(start);
        worker.dispatch_uncertain = self.dynamic.contains(start) || self.unread.contains(start);

        worker.dynamic_dispatch = worker.dispatch_uncertain || self.fallback.contains(start);
        worker.wildcard = worker.dynamic_dispatch || worker.jobs.is_empty();
        true
    }
}
