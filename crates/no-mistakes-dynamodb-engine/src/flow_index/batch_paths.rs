mod proof;

use super::{Binding, FlowIndex, Request};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct Path {
    send: Option<usize>,
    before: FxHashMap<Request, Option<Binding>>,
    after: FxHashMap<Request, Option<Binding>>,
    stripped: FxHashSet<usize>,
    observed_leftovers: bool,
    no_leftovers: FxHashSet<usize>,
    delayed_before: bool,
    delayed_after: bool,
}

impl Path {
    fn set(&mut self, id: &Request, value: Option<Binding>) {
        let writes = if self.send.is_some() {
            &mut self.after
        } else {
            &mut self.before
        };
        writes.insert(id.clone(), value);
    }

    pub(super) fn write_member(&mut self, id: &Request) {
        // Only the current response has separate field-level invalidation.
        if !matches!(self.value(id), Some(Some(Binding::Call(call))) if self.send == Some(call)) {
            self.set(id, None);
        }
    }

    fn value(&self, id: &Request) -> Option<Option<Binding>> {
        self.after.get(id).or_else(|| self.before.get(id)).copied()
    }
}

pub(crate) struct BatchPaths {
    pub live: Vec<Path>,
    pub continuing: Vec<Path>,
    pub blocks: Vec<(String, Vec<Path>)>,
    pub switches: Vec<Vec<Path>>,
    pub chunk: Option<Request>,
    pub guard: bool,
    pub conditional_expression: bool,
    pub truthy_at_entry: Option<Request>,
    pub labeled: bool,
    pub unsupported: bool,
    pub unproven_update: bool,
}

pub(crate) enum BatchProof {
    Subset { backoff: bool },
    FullBatch,
    Unproven,
}

impl Default for BatchPaths {
    fn default() -> Self {
        Self {
            live: vec![Path::default()],
            continuing: Vec::new(),
            blocks: Vec::new(),
            switches: Vec::new(),
            chunk: None,
            guard: false,
            conditional_expression: false,
            truthy_at_entry: None,
            labeled: false,
            unsupported: false,
            unproven_update: false,
        }
    }
}

impl BatchPaths {
    pub fn join(&mut self, other: Vec<Path>) {
        self.live.extend(other);
        // Keep branch expansion bounded even in generated functions.
        if self.live.len() + self.continuing.len() > 32 {
            self.unsupported = true;
            self.live.clear();
            self.continuing.clear();
        }
    }

    pub fn send(&mut self, call: usize) {
        for path in &mut self.live {
            self.unsupported |= path.send.replace(call).is_some();
            path.observed_leftovers = false;
        }
    }

    pub fn write(&mut self, id: &Request, value: Option<Binding>, alias: Option<&Request>) {
        for path in &mut self.live {
            let value = alias.and_then(|source| path.value(source)).unwrap_or(value);
            path.set(id, value);
        }
    }

    // A finalizer can run on several paths with different receiver bindings.
    // An exiting path must not invalidate the subset on a continuing path.
    pub fn write_subset(&mut self, id: &Request, source: &Request, call: usize) {
        for path in &mut self.live {
            let value = (path.value(source) == Some(Some(Binding::Call(call))))
                .then_some(Binding::Subset(call));
            path.set(id, value);
        }
    }

    pub fn observe_leftovers(&mut self, call: usize) {
        for path in &mut self.live {
            path.observed_leftovers |= path.send == Some(call) && !path.stripped.contains(&call);
        }
    }

    pub fn observed_leftovers(&self) -> impl Iterator<Item = usize> + '_ {
        self.live.iter().filter_map(|path| {
            let call = path.send?;
            (path.observed_leftovers && !path.no_leftovers.contains(&call)).then_some(call)
        })
    }

    pub fn strip(&mut self, call: usize) {
        for path in &mut self.live {
            path.stripped.insert(call);
        }
    }

    pub fn no_leftovers(&mut self, source: &Request) {
        for path in &mut self.live {
            if let Some(Some(Binding::Subset(call))) = path.value(source) {
                if path.send == Some(call) {
                    path.no_leftovers.insert(call);
                }
            }
        }
    }

    pub fn drops_leftovers(&self, call: usize) -> bool {
        self.live
            .iter()
            .chain(&self.continuing)
            .any(|path| path.stripped.contains(&call) && !path.no_leftovers.contains(&call))
    }

    pub fn stripped_calls(&self) -> impl Iterator<Item = usize> + '_ {
        self.live
            .iter()
            .flat_map(|path| path.stripped.difference(&path.no_leftovers).copied())
    }

    pub fn may_be_stripped(&self, call: usize) -> bool {
        self.live.iter().any(|path| path.stripped.contains(&call))
    }

    pub fn proves_binding(&self, id: &Request, binding: Binding) -> bool {
        !self.unsupported
            && !self.live.is_empty()
            && self
                .live
                .iter()
                .all(|path| path.value(id) == Some(Some(binding)))
    }

    pub fn delay(&mut self) {
        for path in &mut self.live {
            if path.send.is_some() {
                path.delayed_after = true;
            } else {
                path.delayed_before = true;
            }
        }
    }

    pub fn carry(&mut self) {
        self.guard |= self.live.iter().any(|path| path.send.is_none());
        self.continuing.append(&mut self.live);
    }

    pub fn break_to(&mut self, label: Option<&str>) {
        let paths = std::mem::take(&mut self.live);
        if let Some((_, exits)) =
            label.and_then(|label| self.blocks.iter_mut().rev().find(|(name, _)| name == label))
        {
            exits.extend(paths);
        }
    }
}

impl FlowIndex {
    pub fn batch_paths(&mut self) -> Option<&mut BatchPaths> {
        Some(&mut self.active()?.batch_paths)
    }

    pub fn batch_entry(&mut self) -> Vec<Path> {
        self.batch_paths()
            .map_or_else(Vec::new, |paths| paths.live.clone())
    }

    pub fn batch_switch(&mut self, incoming: Vec<Path>) -> Vec<Path> {
        self.batch_paths().map_or_else(Vec::new, |paths| {
            std::mem::replace(&mut paths.live, incoming)
        })
    }

    pub fn batch_join(&mut self, paths: Vec<Path>) {
        if let Some(batch) = self.batch_paths() {
            batch.join(paths);
        }
    }

    fn same_batch_request(&self, call: usize, request: &Request) -> bool {
        matches!(self.calls.get(&call).map(|response| response.requests.as_slice()),
            Some([Some(other)]) if other == request)
    }
}
