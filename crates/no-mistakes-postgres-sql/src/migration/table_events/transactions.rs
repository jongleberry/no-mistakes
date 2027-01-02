mod transaction;
use transaction::Transaction;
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
    facts: &mut crate::SqlSchemaFileFacts,
    marker_pos: impl Fn(&[usize]) -> (usize, usize),
    markers: &[Marker],
    expire_autocommit: bool,
) {
    let events = &mut facts.schema_events;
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
    events.retain(|event| {
        let Some(EventRetention::Drop(at)) = retention.next() else {
            return true;
        };
        use crate::schema_state::{SqlSchemaEventKind, SqlSchemaTableMutation};
        if event.source_order.len() == 1
            && matches!(
                event.kind,
                SqlSchemaEventKind::CreateTable(_)
                    | SqlSchemaEventKind::AlterTable {
                        mutation: SqlSchemaTableMutation::Inherit { .. },
                        ..
                    }
            )
        {
            facts.rolled_back_declarations.push(event.clone());
        }
        if matches!(
            event.kind,
            SqlSchemaEventKind::AlterTable {
                mutation: SqlSchemaTableMutation::RenameTable { .. },
                ..
            }
        ) {
            facts
                .rolled_back_renames
                .push((event.clone(), marker_pos(&markers[at].order)));
        }
        false
    });
}

pub(super) fn retained_events(
    orders: &[&[usize]],
    markers: &[Marker],
    expire_autocommit: bool,
) -> Vec<bool> {
    event_retention(orders, markers, expire_autocommit, |_| false)
        .into_iter()
        .map(|state| !matches!(state, EventRetention::Drop(_)))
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
    let apply_marker = |at: usize,
                        transaction: &mut Transaction,
                        do_pending: &mut DoPending,
                        retention: &mut [EventRetention]| {
        let marker = &markers[at];
        if marker.order.len() > 1 {
            if !transaction.active && expire_autocommit {
                do_pending.apply_marker(at, marker, retention);
            }
            return;
        }
        do_pending.clear();
        transaction.apply(at, &marker.command, retention);
    };
    for (index, order) in orders.iter().enumerate() {
        while markers
            .get(marker_at)
            .is_some_and(|marker| marker.order.as_slice() <= *order)
        {
            apply_marker(marker_at, &mut transaction, &mut do_pending, &mut retention);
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
    for marker in marker_at..markers.len() {
        apply_marker(marker, &mut transaction, &mut do_pending, &mut retention);
    }
    transaction.commit_open();
    retention
}
