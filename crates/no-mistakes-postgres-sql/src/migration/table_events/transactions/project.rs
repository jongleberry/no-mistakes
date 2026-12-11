use super::state::{DoScope, TxState};
use super::{retained_events, Marker};
use crate::schema_state::{
    SqlQualifiedName, SqlSchemaEvent, SqlSchemaEventKind, SqlSchemaTableMutation,
};
use crate::types::{SqlCreationNamespace, SqlTableSchemaEvent, SqlUnanalyzableStatement};

mod apply;
use apply::ProjectState;

pub(super) struct RenameEvent<'a> {
    pub(super) order: &'a [usize],
    pub(super) table: &'a SqlQualifiedName,
    pub(super) new: &'a str,
    pub(super) search_path: Option<&'a SqlCreationNamespace>,
}

pub(in crate::migration::table_events) fn project_table_events(
    events: &mut Vec<SqlTableSchemaEvent>,
    schema_events: &[SqlSchemaEvent],
    markers: &[Marker],
    marker_pos: impl Fn(&[usize]) -> (usize, usize),
    statement_end: impl Fn(usize) -> Option<(usize, usize)>,
    expire_autocommit: bool,
) -> Vec<(SqlTableSchemaEvent, (usize, usize))> {
    let mut renames: Vec<_> = schema_events
        .iter()
        .filter_map(|event| match &event.kind {
            SqlSchemaEventKind::AlterTable {
                table,
                mutation: SqlSchemaTableMutation::RenameTable { new },
                ..
            } => Some(RenameEvent {
                order: &event.source_order,
                table,
                new,
                search_path: event.search_path.as_ref(),
            }),
            _ => None,
        })
        .collect();
    renames.sort_by(|l, r| l.order.cmp(r.order));
    let mut state = ProjectState {
        rolled_back: vec![None; events.len()],
        drops: Vec::new(),
        tx: TxState::default(),
        do_scope: None,
        expire_autocommit,
    };
    let (mut marker_at, mut rename_at) = (0, 0);
    for (index, event) in events.iter().enumerate() {
        let order = event.source_order();
        let pos = event.position();
        advance_until(
            &mut state,
            Some(order),
            (markers, &renames),
            (&mut marker_at, &mut rename_at),
            (&marker_pos, &statement_end),
        );
        state.sync_do_scope(order, &statement_end);
        if order.contains(&usize::MAX) {
            continue;
        }
        if state.tx.active {
            state.tx.pending.push(index);
        } else if state.expire_autocommit && order.len() > 1 {
            let scope = state
                .do_scope
                .get_or_insert_with(|| DoScope::new(order[0], pos, &state.tx.session_temps));
            scope.push_event(index, pos);
        }
        state.record_event(event, index, order);
    }
    advance_until(
        &mut state,
        None,
        (markers, &renames),
        (&mut marker_at, &mut rename_at),
        (&marker_pos, &statement_end),
    );
    if let Some(scope) = state.do_scope.take() {
        scope.finish(
            &statement_end,
            &mut state.tx.session_temps,
            &mut state.drops,
        );
    }
    let mut rolled_back_events = Vec::new();
    let mut kept = Vec::with_capacity(events.len());
    for (event, rb) in std::mem::take(events).into_iter().zip(state.rolled_back) {
        match rb {
            None => kept.push(event),
            Some(pos) if pos != (0, 0) => rolled_back_events.push((event, pos)),
            Some(_) => {}
        }
    }
    *events = kept;
    if !state.drops.is_empty() {
        events.extend(state.drops);
        events.sort_by(|l, r| l.source_order().cmp(r.source_order()));
    }
    rolled_back_events
}

fn advance_until(
    state: &mut ProjectState,
    limit: Option<&[usize]>,
    (markers, renames): (&[Marker], &[RenameEvent<'_>]),
    (marker_at, rename_at): (&mut usize, &mut usize),
    (marker_pos, statement_end): (
        &impl Fn(&[usize]) -> (usize, usize),
        &impl Fn(usize) -> Option<(usize, usize)>,
    ),
) {
    while let Some(take_marker) = match (
        markers
            .get(*marker_at)
            .filter(|m| limit.is_none_or(|o| m.order.as_slice() <= o)),
        renames
            .get(*rename_at)
            .filter(|r| limit.is_none_or(|o| r.order <= o)),
    ) {
        (Some(m), Some(r)) => Some(m.order.as_slice() <= r.order),
        (Some(_), None) => Some(true),
        (None, Some(_)) => Some(false),
        (None, None) => None,
    } {
        if take_marker {
            state.apply_marker(&markers[*marker_at], marker_pos, statement_end);
            *marker_at += 1;
        } else {
            state.sync_do_scope(renames[*rename_at].order, statement_end);
            state.apply_rename(&renames[*rename_at]);
            *rename_at += 1;
        }
    }
}

pub(in crate::migration::table_events) fn project_routine_drops<'a>(
    statements: &mut [SqlUnanalyzableStatement],
    markers: &[Marker],
    order_at: impl Fn((usize, usize)) -> Option<&'a [usize]>,
    expire_autocommit: bool,
) {
    let mut drops: Vec<_> = statements
        .iter_mut()
        .filter(|statement| statement.drops_routine_inventory())
        .filter_map(|statement| {
            if statement.source_order.len() == 1 {
                // The lenient parser's chunk ordinal omits empty statements.
                let order = order_at((statement.line, statement.column))?;
                statement.source_order = order.to_vec();
            }
            // Remapped statements already carry the enclosing execution path.
            Some(statement)
        })
        .collect();
    drops.sort_unstable_by(|left, right| left.source_order.cmp(&right.source_order));
    let orders: Vec<_> = drops
        .iter()
        .map(|drop| drop.source_order.as_slice())
        .collect();
    let retained = retained_events(&orders, markers, expire_autocommit);
    for (drop, keep) in drops.into_iter().zip(retained) {
        drop.rolled_back_for_replay |= drop.drop_routine && !keep;
    }
}
