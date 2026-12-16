use super::{Command, EventRetention};
#[derive(Default)]
pub(super) struct Transaction {
    pub(super) active: bool,
    pub(super) pending: Vec<usize>,
    savepoints: Vec<(String, usize)>,
}

impl Transaction {
    pub(super) fn apply(&mut self, at: usize, command: &Command, retention: &mut [EventRetention]) {
        match command {
            Command::Begin if !self.active => {
                self.active = true;
                self.pending.clear();
                self.savepoints.clear();
            }
            Command::Commit if self.active => self.commit(retention, false),
            Command::CommitAndChain if self.active => self.commit(retention, true),
            Command::Rollback if self.active => self.rollback(at, retention, false),
            Command::RollbackAndChain if self.active => self.rollback(at, retention, true),
            Command::Savepoint(name) if self.active => {
                self.savepoints.push((name.clone(), self.pending.len()));
            }
            Command::RollbackTo(name) if self.active => self.rollback_to(at, name, retention),
            Command::Release(name) if self.active => self.release(name),
            _ => {}
        }
    }

    fn commit(&mut self, retention: &mut [EventRetention], chain: bool) {
        for index in self.pending.drain(..) {
            retention[index] = EventRetention::Keep;
        }
        self.savepoints.clear();
        self.active = chain;
    }

    fn rollback(&mut self, at: usize, retention: &mut [EventRetention], chain: bool) {
        for index in self.pending.drain(..) {
            retention[index] = EventRetention::Drop(at);
        }
        self.savepoints.clear();
        self.active = chain;
    }

    fn rollback_to(&mut self, at: usize, name: &str, retention: &mut [EventRetention]) {
        let Some(savepoint) = self
            .savepoints
            .iter()
            .rposition(|(current, _)| current == name)
        else {
            return;
        };
        let keep = self.savepoints[savepoint].1;
        for index in self.pending.drain(keep..) {
            retention[index] = EventRetention::Drop(at);
        }
        self.savepoints.truncate(savepoint + 1);
    }

    fn release(&mut self, name: &str) {
        if let Some(savepoint) = self
            .savepoints
            .iter()
            .rposition(|(current, _)| current == name)
        {
            self.savepoints.truncate(savepoint);
        }
    }

    pub(super) fn commit_open(&mut self) {
        // The transaction may continue in another migration file. Do not discard
        // events merely because this per-file fact pass ends before its outcome.
        self.pending.clear();
    }
}
