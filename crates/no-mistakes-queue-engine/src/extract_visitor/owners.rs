//! Which worker the walk is inside, and what it noted for that worker.
//!
//! A processor can be declared before its worker, and the pre-pass also sees
//! declarations that the walk rejects. A worker is therefore named by where its
//! declaration starts, and becomes an index into `facts.workers` only in
//! [`WorkerOwners::settle`], after the walk has recorded every worker. Its
//! caller supplies the one declaration-start-to-index map.
use crate::extract_model::{ProcessorModule, SweepCall};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use std::ops::Range;

#[derive(Default)]
pub(crate) struct WorkerOwners {
    pub(super) dead: Vec<oxc_span::Span>,
    stack: Vec<(u32, Vec<u32>)>,
    pub(super) alternatives: FxHashMap<u32, Vec<u32>>,
    pub(super) imported: FxHashMap<u32, Vec<ProcessorModule>>,
    pub(super) unread: FxHashSet<u32>,
    pub(super) pending: FxHashSet<u32>,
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
        // Speculative constructor spans collect dispatch, but cannot claim
        // side effects from the nearest unambiguous worker registration.
        for (_, owners) in self.stack.iter().rev() {
            let mut confirmed = owners.iter().filter(|id| !self.pending.contains(id));
            if let Some(worker) = confirmed.next() {
                return confirmed.next().is_none().then_some(*worker);
            }
        }
        None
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
}

#[path = "owners_settle.rs"]
mod settle;
