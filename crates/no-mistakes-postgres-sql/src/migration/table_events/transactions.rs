mod parse;
mod project;
mod state;
pub(super) use parse::{parse, parse_do_command};
pub(super) use project::{project_routine_drops, project_table_events};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Marker {
    pub(super) order: Vec<usize>,
    pub(super) command: Command,
}

impl Marker {
    pub(super) fn is_rollback(&self) -> bool {
        matches!(self.command, Command::Rollback | Command::RollbackAndChain)
    }
}

#[cfg(test)]
#[path = "transactions/tests.rs"]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Begin,
    Commit,
    CommitAndChain,
    PossibleCommit,
    Rollback,
    RollbackAndChain,
    Savepoint(String),
    RollbackTo(String),
    Release(String),
}

pub(super) fn retain_schema_events(
    events: &mut Vec<crate::schema_state::SqlSchemaEvent>,
    markers: &[Marker],
    expire_autocommit: bool,
) {
    let orders: Vec<&[usize]> = events.iter().map(|e| e.source_order.as_slice()).collect();
    let mut retained = retained_events(&orders, markers, expire_autocommit).into_iter();
    events.retain(|_| retained.next().unwrap_or(true));
}

/// Keep only schema events that are not inside a known rolled-back transaction or DO rollback.
/// Events without a reliable lexical position, and events in transactions that
/// remain open at EOF, are retained conservatively.
pub(super) fn retained_events(
    orders: &[&[usize]],
    markers: &[Marker],
    expire_autocommit: bool,
) -> Vec<bool> {
    let mut retained = vec![true; orders.len()];
    let mut transaction = Transaction::default();
    let mut do_pending: Option<(usize, Vec<usize>)> = None;
    let mut marker_at = 0;
    let apply_marker = |marker: &Marker,
                        transaction: &mut Transaction,
                        do_pending: &mut Option<(usize, Vec<usize>)>,
                        retained: &mut [bool]| {
        if marker.order.len() > 1 {
            if !transaction.active && expire_autocommit {
                if let Some((do_ord, pending)) = do_pending {
                    if *do_ord == marker.order[0] {
                        match marker.command {
                            // Earlier events may have committed, while later events
                            // remain eligible for a definite rollback.
                            Command::Commit | Command::CommitAndChain | Command::PossibleCommit => {
                                pending.clear();
                            }
                            Command::Rollback | Command::RollbackAndChain => {
                                for index in pending.drain(..) {
                                    retained[index] = false;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            return;
        }
        *do_pending = None;
        transaction.apply(&marker.command, retained);
    };
    for (index, order) in orders.iter().enumerate() {
        while markers.get(marker_at).is_some_and(|marker| {
            marker.order.as_slice() < *order
                || marker.order.as_slice() == *order && marker.command != Command::PossibleCommit
        }) {
            apply_marker(
                &markers[marker_at],
                &mut transaction,
                &mut do_pending,
                &mut retained,
            );
            marker_at += 1;
        }
        if order.contains(&usize::MAX) {
            continue;
        }
        if transaction.active {
            transaction.pending.push(index);
        } else if expire_autocommit && order.len() > 1 {
            let entry = do_pending.get_or_insert_with(|| (order[0], Vec::new()));
            if entry.0 != order[0] {
                *entry = (order[0], Vec::new());
            }
            entry.1.push(index);
        }
    }
    for marker in &markers[marker_at..] {
        apply_marker(marker, &mut transaction, &mut do_pending, &mut retained);
    }
    transaction.commit_open();
    retained
}

#[derive(Default)]
struct Transaction {
    active: bool,
    pending: Vec<usize>,
    savepoints: Vec<(String, usize)>,
}

impl Transaction {
    fn apply(&mut self, command: &Command, retained: &mut [bool]) {
        match command {
            Command::Begin if !self.active => {
                self.active = true;
                self.pending.clear();
                self.savepoints.clear();
            }
            Command::Commit if self.active => self.commit(retained, false),
            Command::CommitAndChain if self.active => self.commit(retained, true),
            Command::Rollback if self.active => self.rollback(retained, false),
            Command::RollbackAndChain if self.active => self.rollback(retained, true),
            Command::Savepoint(name) if self.active => {
                self.savepoints.push((name.clone(), self.pending.len()));
            }
            Command::RollbackTo(name) if self.active => self.rollback_to(name, retained),
            Command::Release(name) if self.active => self.release(name),
            _ => {}
        }
    }

    fn commit(&mut self, retained: &mut [bool], chain: bool) {
        for index in self.pending.drain(..) {
            retained[index] = true;
        }
        self.savepoints.clear();
        self.active = chain;
    }

    fn rollback(&mut self, retained: &mut [bool], chain: bool) {
        for index in self.pending.drain(..) {
            retained[index] = false;
        }
        self.savepoints.clear();
        self.active = chain;
    }

    fn rollback_to(&mut self, name: &str, retained: &mut [bool]) {
        let Some(savepoint) = self
            .savepoints
            .iter()
            .rposition(|(current, _)| current == name)
        else {
            return;
        };
        let keep = self.savepoints[savepoint].1;
        for index in self.pending.drain(keep..) {
            retained[index] = false;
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

    fn commit_open(&mut self) {
        // The transaction may continue in another migration file. Do not discard
        // events merely because this per-file fact pass ends before its outcome.
        self.pending.clear();
    }
}
