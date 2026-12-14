mod do_pending;
mod parse;
mod project;
mod state;
use do_pending::{DoPending, EventRetention};
pub(in crate::migration) use parse::{is_do_transaction_command, parse, parse_do_command};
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
    PossibleRollback,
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
    let retention = event_retention(&orders, markers, expire_autocommit, |index| {
        matches!(
            events[index].kind,
            crate::schema_state::SqlSchemaEventKind::CommitTransaction { .. }
                | crate::schema_state::SqlSchemaEventKind::RollbackTransaction { .. }
        )
    });
    for (event, state) in events.iter_mut().zip(retention.iter()) {
        if *state == EventRetention::PossibleRollback {
            crate::migration::dynamic_merge::conditional::record_possible_transaction_rollback(
                event,
            );
        }
    }
    let mut retention = retention.into_iter();
    events.retain(|_| !matches!(retention.next(), Some(EventRetention::Drop)));
}

pub(super) fn retained_events(
    orders: &[&[usize]],
    markers: &[Marker],
    expire_autocommit: bool,
) -> Vec<bool> {
    event_retention(orders, markers, expire_autocommit, |_| false)
        .into_iter()
        .map(|state| state != EventRetention::Drop)
        .collect()
}

fn event_retention(
    orders: &[&[usize]],
    markers: &[Marker],
    expire_autocommit: bool,
    is_txn_control: impl Fn(usize) -> bool,
) -> Vec<EventRetention> {
    let mut retention = vec![EventRetention::Keep; orders.len()];
    let mut transaction = Transaction::default();
    let mut do_pending = DoPending::default();
    let mut marker_at = 0;
    let apply_marker = |marker: &Marker,
                        transaction: &mut Transaction,
                        do_pending: &mut DoPending,
                        retention: &mut [EventRetention]| {
        if marker.order.len() > 1 {
            if !transaction.active && expire_autocommit {
                do_pending.apply_marker(marker.order[0], &marker.command, retention);
            }
            return;
        }
        do_pending.clear();
        transaction.apply(&marker.command, retention);
    };
    for (index, order) in orders.iter().enumerate() {
        while markers
            .get(marker_at)
            .is_some_and(|marker| marker.order.as_slice() <= *order)
        {
            apply_marker(
                &markers[marker_at],
                &mut transaction,
                &mut do_pending,
                &mut retention,
            );
            marker_at += 1;
        }
        if order.contains(&usize::MAX) || is_txn_control(index) {
            continue;
        }
        if transaction.active {
            transaction.pending.push(index);
        } else if expire_autocommit && order.len() > 1 {
            do_pending.push(order[0], index);
        }
    }
    for marker in &markers[marker_at..] {
        apply_marker(marker, &mut transaction, &mut do_pending, &mut retention);
    }
    transaction.commit_open();
    retention
}

#[derive(Default)]
struct Transaction {
    active: bool,
    pending: Vec<usize>,
    savepoints: Vec<(String, usize)>,
}

impl Transaction {
    fn apply(&mut self, command: &Command, retention: &mut [EventRetention]) {
        match command {
            Command::Begin if !self.active => {
                self.active = true;
                self.pending.clear();
                self.savepoints.clear();
            }
            Command::Commit if self.active => self.commit(retention, false),
            Command::CommitAndChain if self.active => self.commit(retention, true),
            Command::Rollback if self.active => self.rollback(retention, false),
            Command::RollbackAndChain if self.active => self.rollback(retention, true),
            Command::Savepoint(name) if self.active => {
                self.savepoints.push((name.clone(), self.pending.len()));
            }
            Command::RollbackTo(name) if self.active => self.rollback_to(name, retention),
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

    fn rollback(&mut self, retention: &mut [EventRetention], chain: bool) {
        for index in self.pending.drain(..) {
            retention[index] = EventRetention::Drop;
        }
        self.savepoints.clear();
        self.active = chain;
    }

    fn rollback_to(&mut self, name: &str, retention: &mut [EventRetention]) {
        let Some(savepoint) = self
            .savepoints
            .iter()
            .rposition(|(current, _)| current == name)
        else {
            return;
        };
        let keep = self.savepoints[savepoint].1;
        for index in self.pending.drain(keep..) {
            retention[index] = EventRetention::Drop;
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
