//! Which worker the walk is inside, and what it noted for that worker.
//!
//! A processor can be declared before its worker, and the pre-pass also sees
//! declarations that the walk rejects. A worker is therefore named by where its
//! declaration starts, and becomes an index into `facts.workers` only in
//! [`WorkerOwners::settle`], after the walk has recorded every worker. Its
//! caller supplies the one declaration-start-to-index map.
use crate::extract_model::{FileData, SweepCall};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use std::ops::Range;

#[derive(Default)]
pub(crate) struct WorkerOwners {
    stack: Vec<u32>,
    jobs: FxHashMap<u32, Vec<String>>,
    job_imports: FxHashMap<u32, Vec<String>>,
    dynamic: FxHashSet<u32>,
    handed_on: FxHashSet<u32>,
    producers: Vec<(usize, u32)>,
    wrappers: Vec<(usize, u32)>,
    sweeps: Vec<(u32, SweepCall)>,
}

impl WorkerOwners {
    pub(crate) fn enter(&mut self, start: u32) {
        self.stack.push(start);
    }

    pub(crate) fn leave(&mut self) {
        self.stack.pop();
    }

    pub(crate) fn inside(&self) -> bool {
        !self.stack.is_empty()
    }

    pub(crate) fn note_job(&mut self, job: String) {
        if let Some(&worker) = self.stack.last() {
            self.jobs.entry(worker).or_default().push(job);
        }
    }

    pub(crate) fn note_job_import(&mut self, local: String) {
        if let Some(&worker) = self.stack.last() {
            self.job_imports.entry(worker).or_default().push(local);
        }
    }

    pub(crate) fn note_dynamic(&mut self) {
        self.dynamic.extend(self.stack.last().copied());
    }

    pub(crate) fn note_handed_on(&mut self) {
        self.handed_on.extend(self.stack.last().copied());
    }

    pub(crate) fn own_producers(&mut self, producers: Range<usize>) {
        if let Some(&worker) = self.stack.last() {
            self.producers.extend(producers.map(|at| (at, worker)));
        }
    }

    pub(crate) fn own_wrapper(&mut self, wrapper: usize) {
        if let Some(&worker) = self.stack.last() {
            self.wrappers.push((wrapper, worker));
        }
    }

    pub(crate) fn note_sweep(&mut self, call: SweepCall) {
        if let Some(&worker) = self.stack.last() {
            self.sweeps.push((worker, call));
        }
    }

    /// A declaration that recorded no worker owns nothing.
    pub(crate) fn settle(&mut self, facts: &mut FileData, recorded: &FxHashMap<u32, usize>) {
        for (at, worker) in self.producers.drain(..) {
            facts.producers[at].worker_index = recorded.get(&worker).copied();
        }
        for (at, worker) in self.wrappers.drain(..) {
            facts.enqueue_wrappers[at].worker_index = recorded.get(&worker).copied();
        }
        for (worker, call) in self.sweeps.drain(..) {
            if let Some(&index) = recorded.get(&worker) {
                facts.workers[index].sweep_calls.push(call);
            }
        }
        for (start, &index) in recorded {
            let worker = &mut facts.workers[index];
            worker.jobs = self.jobs.remove(start).unwrap_or_default();
            worker.jobs.sort();
            worker.jobs.dedup();
            worker.job_imports = self.job_imports.remove(start).unwrap_or_default();
            worker.job_imports.sort();
            worker.job_imports.dedup();
            // A class worker that hands its job object on may handle other names there.
            worker.dynamic_dispatch = self.dynamic.contains(start)
                || (worker.class_worker && self.handed_on.contains(start));
            worker.wildcard = worker.jobs.is_empty() || worker.dynamic_dispatch;
        }
    }
}
